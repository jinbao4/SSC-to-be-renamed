//! Catalog metadata only. Opening a page never starts a media request.
use std::collections::HashSet;

use serde_json::{Value, json};
use tauri::State;

use crate::{
    error::{Error, Result},
    models::{Album, AlbumDetail, AlbumKind, Artist, ArtistDetail, Link, Track},
    state::{AppState, artwork, catalog_uri, credits, parse_track},
};

const OVERVIEW: &str = "1ac33ddab5d39a3a9c27802774e6d78b9405cc188c6f75aed007df2a32737c72";
const DISCOGRAPHY: &str = "5e07d323febb57b4a56a42abbf781490e58764aa45feb6e3dc0591564fc56599";
const ALBUM: &str = "0b6ce3511e1b02e4a40fa95440f992acbe85080eb308af9194322d708fc1914f";
const PAGE_SIZE: usize = 50;

#[tauri::command]
pub async fn artist(state: State<'_, AppState>, uri: String) -> Result<ArtistDetail> {
    load_artist(&uri, |op, hash, vars| state.pathfinder(op, hash, vars)).await
}

#[tauri::command]
pub async fn album(state: State<'_, AppState>, uri: String) -> Result<AlbumDetail> {
    load_album(&uri, |op, hash, vars| state.pathfinder(op, hash, vars)).await
}

fn name(value: &Value) -> Option<&str> {
    value["name"]
        .as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty())
}

fn unavailable(kind: &str) -> Error {
    Error::Other(format!(
        "Spotify couldn’t load this {kind}. It may be unavailable."
    ))
}

// Offsets count raw rows, including unavailable tracks and duplicate releases.
fn page(data: &Value, offset: usize) -> Result<(&[Value], Option<usize>)> {
    let items = data["items"]
        .as_array()
        .ok_or_else(|| Error::Other("Spotify returned incomplete catalog data.".into()))?;
    let end = offset + items.len();
    let more = data["totalCount"]
        .as_u64()
        .is_some_and(|total| total > end as u64);
    let next = data["pagingInfo"]["nextOffset"]
        .as_u64()
        .map(|n| n as usize)
        .or_else(|| more.then_some(end));
    if data["pagingInfo"]["offset"]
        .as_u64()
        .is_some_and(|reported| reported != offset as u64)
        || next.is_some_and(|n| items.is_empty() || n <= offset || n > 10_000)
    {
        return Err(Error::Other(
            "Spotify returned inconsistent catalog pages.".into(),
        ));
    }
    Ok((items, next))
}

fn release(value: &Value, default: &AlbumKind, fallback: &[Link]) -> Option<Album> {
    let uri = value["uri"]
        .as_str()
        .filter(|uri| catalog_uri(uri, "spotify:album:"))?;
    let kind = match value["type"]
        .as_str()
        .unwrap_or_default()
        .to_ascii_uppercase()
        .as_str()
    {
        "ALBUM" => AlbumKind::Album,
        "EP" => AlbumKind::Ep,
        "SINGLE" => AlbumKind::Single,
        "COMPILATION" => AlbumKind::Compilation,
        _ => default.clone(),
    };
    let date = &value["date"];
    let year = date["year"]
        .as_u64()
        .filter(|y| (1000..=9999).contains(y))
        .map(|y| y.to_string())
        .or_else(|| {
            date["isoString"]
                .as_str()?
                .get(..4)
                .filter(|s| s.bytes().all(|b| b.is_ascii_digit()))
                .map(str::to_owned)
        })
        .unwrap_or_default();
    let (_, mut artists) = credits(value);
    if artists.is_empty() {
        artists.extend_from_slice(fallback);
    }
    Some(Album {
        uri: uri.to_owned(),
        name: name(value)?.to_owned(),
        kind,
        year,
        artists,
        image: artwork(&value["coverArt"], 400),
    })
}

fn fill_track(track: &mut Track, artists: &[Link], album: Option<&Album>) {
    if track.artist.is_empty() {
        track.artists = artists.to_vec();
        track.artist = artists
            .iter()
            .map(|a| a.name.as_str())
            .collect::<Vec<_>>()
            .join(", ");
    }
    if let Some(album) = album {
        track.album = album.name.clone();
        track.album_uri = Some(album.uri.clone());
        if track.artwork.is_none() {
            track.artwork = album.image.clone();
        }
    }
}

async fn load_artist<F: Future<Output = Result<Value>>>(
    uri: &str,
    query: impl Fn(&'static str, &'static str, Value) -> F,
) -> Result<ArtistDetail> {
    if !catalog_uri(uri, "spotify:artist:") {
        return Err(Error::InvalidInput("Expected a Spotify artist."));
    }
    let response = query(
        "queryArtistOverview",
        OVERVIEW,
        json!({"uri":uri, "locale":""}),
    )
    .await?;
    let data = &response["data"]["artistUnion"];
    if data["uri"] != uri {
        return Err(unavailable("artist"));
    }
    let artist = Artist {
        uri: uri.to_owned(),
        name: name(&data["profile"])
            .ok_or_else(|| unavailable("artist"))?
            .to_owned(),
        image: artwork(&data["visuals"]["avatarImage"], 400)
            .or_else(|| artwork(&data["headerImage"]["data"], 640)),
    };
    let main = [Link {
        uri: uri.to_owned(),
        name: artist.name.clone(),
    }];
    let disc = &data["discography"];
    let mut seen = HashSet::new();
    let mut releases = Vec::new();
    for (field, operation, kind) in [
        ("albums", "queryArtistDiscographyAlbums", AlbumKind::Album),
        (
            "singles",
            "queryArtistDiscographySingles",
            AlbumKind::Single,
        ),
        (
            "compilations",
            "queryArtistDiscographyCompilations",
            AlbumKind::Compilation,
        ),
    ] {
        if disc[field].is_null() {
            continue;
        }
        let mut offset = 0;
        let mut section = &disc[field];
        let mut response;
        loop {
            let (items, next) = page(section, offset)?;
            for group in items {
                // One card per release group. Some editions have no usable page.
                let candidates = group["releases"]["items"]
                    .as_array()
                    .map(Vec::as_slice)
                    .unwrap_or_else(|| std::slice::from_ref(group));
                for item in candidates {
                    let Some(album) = release(item, &kind, &main) else {
                        continue;
                    };
                    if seen.insert(album.uri.clone()) {
                        let date = item["date"]["isoString"]
                            .as_str()
                            .unwrap_or_default()
                            .to_owned();
                        releases.push((date, album));
                    }
                    break;
                }
            }
            let Some(next) = next else { break };
            offset = next;
            response = query(
                operation,
                DISCOGRAPHY,
                json!({
                    "uri":uri, "offset":offset,"limit":PAGE_SIZE,"order":"DATE_DESC"
                }),
            )
            .await?;
            let more = &response["data"]["artistUnion"];
            if more["uri"].as_str().is_some_and(|id| id != uri) {
                return Err(unavailable("artist"));
            }
            section = &more["discography"][field];
        }
    }
    // Popular releases can also supply missing names for the top tracks.
    for item in disc["popularReleasesAlbums"]["items"]
        .as_array()
        .into_iter()
        .flatten()
    {
        if let Some(album) = release(item, &AlbumKind::Album, &main)
            && seen.insert(album.uri.clone())
        {
            releases.push((
                item["date"]["isoString"]
                    .as_str()
                    .unwrap_or_default()
                    .to_owned(),
                album,
            ));
        }
    }
    releases.sort_by(|(da, a), (db, b)| b.year.cmp(&a.year).then_with(|| db.cmp(da)));
    let albums: Vec<_> = releases.into_iter().map(|(_, album)| album).collect();
    let mut popular = Vec::new();
    for row in disc["topTracks"]["items"].as_array().into_iter().flatten() {
        if let Some(mut track) = parse_track(&row["track"]) {
            let album = albums
                .iter()
                .find(|a| Some(&a.uri) == track.album_uri.as_ref());
            fill_track(&mut track, &main, album);
            popular.push(track);
        }
    }
    Ok(ArtistDetail {
        artist,
        monthly_listeners: data["stats"]["monthlyListeners"].as_u64(),
        popular,
        albums,
    })
}

async fn load_album<F: Future<Output = Result<Value>>>(
    uri: &str,
    query: impl Fn(&'static str, &'static str, Value) -> F,
) -> Result<AlbumDetail> {
    if !catalog_uri(uri, "spotify:album:") {
        return Err(Error::InvalidInput("Expected a Spotify album."));
    }
    let request = |offset: usize| {
        query(
            "getAlbum",
            ALBUM,
            json!({
                "uri": uri, "locale": "", "offset": offset, "limit": PAGE_SIZE
            }),
        )
    };
    let mut offset = 0;
    let mut response = request(offset).await?;
    let album = release(&response["data"]["albumUnion"], &AlbumKind::Album, &[])
        .ok_or_else(|| unavailable("album"))?;
    let mut tracks = Vec::new();
    loop {
        let data = &response["data"]["albumUnion"];
        if data["uri"] != uri {
            return Err(unavailable("album"));
        }
        let (items, next) = page(&data["tracksV2"], offset)?;
        // Keep disc order and repeated recordings exactly as the album lists them.
        for item in items {
            if let Some(mut track) = parse_track(&item["track"]) {
                fill_track(&mut track, &album.artists, Some(&album));
                tracks.push(track);
            }
        }
        let Some(next) = next else { break };
        offset = next;
        response = request(offset).await?;
    }
    Ok(AlbumDetail { album, tracks })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use tauri::async_runtime::block_on;

    fn track(id: &str) -> Value {
        json!({"track":{
            "uri":format!("spotify:track:{id}"), "name":id,
            "duration":{"totalMilliseconds":125000}
        }})
    }

    #[test]
    fn album_pages_keep_order_duplicates_and_context_when_rows_are_skipped() {
        let offsets = RefCell::new(Vec::new());
        let uri = "spotify:album:box";
        let offsets_ref = &offsets;
        let result = block_on(load_album(uri, |op, hash, vars| async move {
            assert_eq!((op,hash), ("getAlbum", ALBUM));
            assert_eq!(vars["uri"],uri);
            let offset = vars["offset"].as_u64().unwrap();
            offsets_ref.borrow_mut().push(offset);
            let items = match offset {
                0 => {
                    let mut blocked = track("blocked");
                    blocked["track"]["playability"] = json!({"playable":false});
                    vec![track("first"), json!({"track":null}), blocked]
                }
                3 => {
                    let mut guest = track("second");
                    guest["track"]["artists"] = json!({"items":[{"uri":"spotify:artist:guest","profile":{"name":"Guest"}}]});
                    guest["track"]["contentRating"] = json!({"label":"EXPLICIT"});
                    vec![guest, track("first")]
                }
                _ => panic!("unexpected page"),
            };
            Ok(json!({"data":{"albumUnion":{
                "uri":uri,"name":"Record","type":"EP","date":{"isoString":"2023-11-05T00:00:00Z"},
                "artists":{"items":[{"uri":"spotify:artist:main","profile":{"name":"Main"}}]},
                "coverArt":{"sources":[{"url":"https://img.example/a","width":640}]},
                "tracksV2":{"items":items,"totalCount":5}
            }}}))
        })).unwrap();
        assert_eq!(*offsets.borrow(), [0, 3]);
        let raw = serde_json::to_value(result).unwrap();
        assert_eq!(raw["album"]["kind"], "EP");
        assert_eq!(raw["album"]["year"], "2023");
        let rows = raw["tracks"].as_array().unwrap();
        assert_eq!(
            rows.iter()
                .map(|r| r["title"].as_str().unwrap())
                .collect::<Vec<_>>(),
            ["first", "second", "first"]
        );
        assert_eq!(rows[0]["artist"], "Main");
        assert_eq!(rows[0]["durationMs"], 125000);
        assert_eq!(rows[1]["explicit"], true);
        assert_eq!(rows[1]["artists"][0]["uri"], "spotify:artist:guest");
        assert_eq!(rows[1]["albumUri"], uri);
        assert_eq!(rows[1]["artwork"], "https://img.example/a");
    }

    #[test]
    fn artist_paginates_only_incomplete_groups_and_enriches_top_tracks() {
        let calls = RefCell::new(Vec::new());
        let uri = "spotify:artist:main";
        let calls_ref = &calls;
        let result = block_on(load_artist(uri, |op, _, vars| async move {
            calls_ref.borrow_mut().push(op);
            assert_eq!(vars["uri"],uri);
            let old = json!({"uri":"spotify:album:old","name":"First","date":{"year":2020}});
            let group = |item:Value| json!({"releases":{"items":[null,item,{"uri":"spotify:album:extra","name":"Edition"}]}});
            let doc = match op {
                "queryArtistOverview" => {
                    let mut popular = track("z");
                    popular["track"]["albumOfTrack"] = json!({"uri":"spotify:album:next"});
                    json!({
                        "uri":uri, "profile":{"name":"Main"},"stats":{"monthlyListeners":1234},
                        "visuals":{"avatarImage":{"sources":[{"url":"http://untrusted"},{"url":"https://img.example/artist","width":500}]}},
                        "discography":{
                            "topTracks":{"items":[popular, null, track("a")]},
                            "albums":{"totalCount":2,"items":[group(old.clone())]},
                            "singles":{"items":[group(json!({"uri":"spotify:album:one","name":"Single","date":{"year":2025}}))]},
                            "compilations":{"items":[group(json!({"uri":"spotify:album:comp","name":"Collection"}))]},
                            "popularReleasesAlbums":{"items":[old]}
                        }
                    })
                }
                "queryArtistDiscographyAlbums" => {
                    assert_eq!(vars["offset"],1);
                    json!({"discography":{"albums":{"totalCount":2,"items":[group(json!({
                        "name":"Next","uri":"spotify:album:next","date":{"year":2024},
                        "coverArt":{"sources":[{"url":"https://img.example/next"}]}
                    }))]}}})
                }
                _=>panic!("unnecessary catalog request"),
            };
            Ok(json!({"data":{"artistUnion":doc}}))
        })).unwrap();
        assert_eq!(calls.borrow().len(), 2);
        let raw = serde_json::to_value(result).unwrap();
        assert_eq!(raw["artist"]["image"], "https://img.example/artist");
        assert_eq!(raw["monthlyListeners"], 1234);
        let albums = raw["albums"].as_array().unwrap();
        assert_eq!(
            albums
                .iter()
                .map(|a| a["name"].as_str().unwrap())
                .collect::<Vec<_>>(),
            ["Single", "Next", "First", "Collection"]
        );
        assert_eq!(albums[0]["kind"], "Single");
        assert_eq!(albums[3]["kind"], "Compilation");
        assert_eq!(albums[0]["artists"][0]["uri"], uri);
        assert_eq!(raw["popular"][0]["title"], "z");
        assert_eq!(raw["popular"][0]["album"], "Next");
        assert_eq!(raw["popular"][0]["artwork"], "https://img.example/next");
        assert_eq!(raw["popular"][1]["title"], "a");
    }

    #[test]
    fn invalid_inputs_do_not_send_requests_and_unavailable_results_are_errors() {
        for uri in [
            "",
            "spotify:artist:",
            "spotify:artist:a/b",
            "spotify:album:song",
            "https://example.com",
        ] {
            let result = block_on(load_artist(uri, |_, _, _| async {
                panic!("invalid uri reached network")
            }));
            assert!(matches!(result, Err(Error::InvalidInput(_))));
        }
        assert!(matches!(
            block_on(load_album("spotify:artist:a", |_, _, _| async { panic!() })),
            Err(Error::InvalidInput(_))
        ));
        assert!(
            block_on(load_artist("spotify:artist:a", |_, _, _| async {
                Ok(json!({"data":{"artistUnion":null}}))
            }))
            .is_err()
        );
        let wrong_album = block_on(load_album("spotify:album:b", |_, _, _| async {
            Ok(json!({"data":{"albumUnion":{
                "uri":"spotify:album:different","name":"Other","tracksV2":{"items":[]}
            }}}))
        }));
        assert!(wrong_album.is_err());
        assert!(page(&json!({"items":[],"totalCount":8}), 0).is_err());
        assert!(page(&json!({"items":[1],"pagingInfo":{"nextOffset":5}}), 5).is_err());
    }
}
