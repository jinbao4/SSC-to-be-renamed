//! Public audio enclosures only. Spotify credentials never go to a directory,
//! publisher, redirect destination or the local audio reader.
use crate::{
    error::{Error, Result},
    state::catalog_uri,
};
use hyper::{
    Method, Request, Response, StatusCode, body::Incoming, header, server::conn::http1,
    service::service_fn,
};
use hyper_util::rt::TokioIo;
use quick_xml::{Reader, events::Event};
use reqwest::{Body, Url};
use serde_json::Value;
use std::{collections::VecDeque, convert::Infallible, net::IpAddr, sync::Mutex, time::Duration};
use tokio::{
    net::{TcpListener, lookup_host},
    time::timeout,
};

fn unavailable() -> Error {
    Error::TrackUnavailable(
        "No matching public audio found. Open this episode in Spotify instead.".into(),
    )
}

fn public_ip(ip: IpAddr) -> bool {
    match ip.to_canonical() {
        IpAddr::V4(ip) => {
            let [a, b, c, _] = ip.octets();
            !(ip.is_private()
                || ip.is_loopback()
                || ip.is_link_local()
                || ip.is_documentation()
                || a == 0
                || a >= 224
                || (a == 100 && (64..128).contains(&b))
                || (a == 198 && (18..20).contains(&b))
                || (a == 192 && b == 0 && c == 0))
        }
        IpAddr::V6(ip) => {
            (ip.segments()[0] & 0xe000) == 0x2000
                && !matches!(
                    ip.segments(),
                    [0x2001, 0xdb8, ..] | [0x2002, ..] | [0x2001, 0, ..]
                )
        }
    }
}

fn public_url(url: &Url) -> bool {
    url.scheme() == "https"
        && url.port().is_none()
        && url.username().is_empty()
        && url.password().is_none()
        && url
            .domain()
            .is_some_and(|d| d.contains('.') && !d.ends_with(".local"))
}

// Validate and pin DNS for each hop, including publisher tracking redirects.
async fn fetch(
    mut url: Url,
    method: Method,
    range: Option<&header::HeaderValue>,
) -> Option<reqwest::Response> {
    for _ in 0..9 {
        if !public_url(&url) {
            return None;
        }
        let host = url.domain()?;
        let addrs: Vec<_> = lookup_host((host, 443))
            .await
            .ok()?
            .filter(|addr| public_ip(addr.ip()))
            .collect();
        if addrs.is_empty() {
            return None;
        }
        let client = reqwest::Client::builder()
            .no_proxy()
            .redirect(reqwest::redirect::Policy::none())
            .resolve_to_addrs(host, &addrs)
            .read_timeout(Duration::from_secs(35))
            .user_agent("Marble/0.1 (Podcast Player)")
            .build()
            .ok()?;
        let mut request = client.request(method.clone(), url.clone());
        if let Some(value) = range {
            request = request.header(header::RANGE, value);
        }
        let response = request.send().await.ok()?;
        if !response.status().is_redirection() {
            return Some(response);
        }
        url = url
            .join(response.headers().get(header::LOCATION)?.to_str().ok()?)
            .ok()?;
    }
    None
}

async fn document(url: Url, limit: usize) -> Option<Vec<u8>> {
    let mut response = fetch(url, Method::GET, None)
        .await?
        .error_for_status()
        .ok()?;
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await.ok()? {
        if bytes.len() + chunk.len() > limit {
            return None;
        }
        bytes.extend_from_slice(&chunk);
    }
    Some(bytes)
}

fn normal(s: &str) -> String {
    s.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

fn find_show(results: &Value, name: &str, publisher: &str) -> Option<Url> {
    let mut feeds = Vec::new();
    for row in results["results"].as_array()? {
        if row["collectionName"]
            .as_str()
            .is_none_or(|n| normal(n) != normal(name))
        {
            continue;
        }
        let Some(feed) = row["feedUrl"]
            .as_str()
            .and_then(|s| Url::parse(s).ok())
            .filter(public_url)
        else {
            continue;
        };
        if !publisher.is_empty()
            && row["artistName"]
                .as_str()
                .is_some_and(|p| normal(p) == normal(publisher))
        {
            return Some(feed);
        }
        if !feeds.contains(&feed) {
            feeds.push(feed);
        }
    }
    if feeds.len() == 1 { feeds.pop() } else { None }
}

fn enclosure(xml: &[u8], title: &str) -> Option<Url> {
    let mut reader = Reader::from_reader(xml);
    let wanted = normal(title);
    let (mut inside, mut matched, mut audio) = (false, false, None);
    let mut selected = None;
    loop {
        match reader.read_event().ok()? {
            Event::Start(tag) if tag.name().as_ref() == "item" => {
                inside = true;
                matched = false;
                audio = None;
            }
            Event::Start(tag) if inside && tag.local_name().as_ref() == "title" => {
                let text = reader.read_text(tag.name()).ok()?;
                let text = text.xml10_content();
                let raw = text.trim();
                let name = match raw
                    .strip_prefix("<![CDATA[")
                    .and_then(|s| s.strip_suffix("]]>"))
                {
                    Some(name) => normal(name),
                    None => normal(&quick_xml::escape::unescape(raw).ok()?),
                };
                matched |= name == wanted;
            }
            Event::Start(tag) | Event::Empty(tag)
                if inside && tag.name().as_ref() == "enclosure" =>
            {
                let field = |name: &str| {
                    tag.try_get_attribute(name)
                        .ok()
                        .flatten()?
                        .normalized_value(quick_xml::XmlVersion::Implicit1_0)
                        .ok()
                        .map(|s| s.into_owned())
                };
                if field("type").is_none_or(|mime| {
                    mime.starts_with("audio/") || mime == "application/octet-stream"
                }) {
                    audio = field("url")
                        .and_then(|u| Url::parse(&u).ok())
                        .filter(public_url);
                }
            }
            Event::End(tag) if tag.name().as_ref() == "item" => {
                if matched && let Some(url) = audio.take() {
                    if selected.as_ref().is_some_and(|known| *known != url) {
                        return None;
                    }
                    selected = Some(url);
                }
                inside = false;
            }
            Event::Eof => return selected,
            _ => {}
        }
    }
}

async fn lookup(show: &str, publisher: &str, title: &str) -> Option<Url> {
    let mut directory = Url::parse("https://itunes.apple.com/search").ok()?;
    directory.query_pairs_mut().extend_pairs([
        ("media", "podcast"),
        ("entity", "podcast"),
        ("limit", "15"),
        ("term", show),
    ]);
    let results: Value = serde_json::from_slice(&document(directory, 2 << 20).await?).ok()?;
    let feed = find_show(&results, show, publisher)?;
    // Shows with thousands of episodes have feeds of 10 MB and more.
    let data = document(feed, 32 << 20).await?;
    enclosure(&data, title)
}

#[tauri::command]
pub async fn resolve_episode(
    uri: String,
    show: String,
    publisher: String,
    title: String,
) -> Result<String> {
    if !catalog_uri(&uri, "spotify:episode:")
        || show.trim().is_empty()
        || title.trim().is_empty()
        || show.len() + publisher.len() + title.len() > 4096
    {
        return Err(Error::InvalidInput(
            "Expected a podcast episode and its show.",
        ));
    }
    let audio = timeout(Duration::from_secs(25), lookup(&show, &publisher, &title))
        .await
        .map_err(|_| Error::Network("Podcast lookup timed out.".into()))?
        .ok_or_else(unavailable)?;
    serve(audio).await
}

// Keep WebKit's media policy narrow. A random local path exposes one audio
// enclosure, streams it without buffering the full episode, and supports seeks.
fn failure(code: StatusCode) -> Response<Body> {
    Response::builder()
        .status(code)
        .body(Body::default())
        .unwrap()
}

async fn relay(request: Request<Incoming>, path: &str, audio: Url) -> Response<Body> {
    if request.uri().path() != path || !matches!(*request.method(), Method::GET | Method::HEAD) {
        return failure(StatusCode::NOT_FOUND);
    }
    let range = request.headers().get(header::RANGE);
    let Ok(Some(source)) = timeout(
        Duration::from_secs(25),
        fetch(audio, request.method().clone(), range),
    )
    .await
    else {
        return failure(StatusCode::BAD_GATEWAY);
    };
    audio_response(source)
}

fn audio_response(source: reqwest::Response) -> Response<Body> {
    let status = source.status();
    if !matches!(
        status,
        StatusCode::OK | StatusCode::PARTIAL_CONTENT | StatusCode::RANGE_NOT_SATISFIABLE
    ) {
        return failure(StatusCode::BAD_GATEWAY);
    }
    let mime = source
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("audio/mpeg");
    if !mime.starts_with("audio/")
        && !mime.starts_with("application/octet-stream")
        && status != StatusCode::RANGE_NOT_SATISFIABLE
    {
        return failure(StatusCode::UNSUPPORTED_MEDIA_TYPE);
    }
    let mut response = Response::builder()
        .status(status)
        .header(header::CACHE_CONTROL, "no-store")
        .header(
            header::CONTENT_TYPE,
            if mime.starts_with("audio/") {
                mime
            } else {
                "audio/mpeg"
            },
        );
    for name in [
        header::CONTENT_LENGTH,
        header::CONTENT_RANGE,
        header::ACCEPT_RANGES,
    ] {
        if let Some(value) = source.headers().get(&name) {
            response = response.header(name, value);
        }
    }
    response.body(Body::from(source)).unwrap()
}

async fn serve(audio: Url) -> Result<String> {
    static ACTIVE: Mutex<VecDeque<tokio::task::AbortHandle>> = Mutex::new(VecDeque::new());
    let listener = TcpListener::bind(("127.0.0.1", 0)).await?;
    let path = format!("/{}/episode", uuid::Uuid::new_v4());
    let local = format!("http://{}{path}", listener.local_addr()?);
    let task = tokio::spawn(async move {
        let _ = timeout(Duration::from_secs(12 * 3600), async {
            while let Ok((socket, _)) = listener.accept().await {
                let (path, audio) = (path.clone(), audio.clone());
                tokio::spawn(async move {
                    let service = service_fn(|req| async {
                        Ok::<_, Infallible>(relay(req, &path, audio.clone()).await)
                    });
                    let conn = http1::Builder::new()
                        .keep_alive(false)
                        .serve_connection(TokioIo::new(socket), service);
                    let _ = timeout(Duration::from_secs(12 * 3600), conn).await;
                });
            }
        })
        .await;
    });
    let mut active = ACTIVE.lock().map_err(|_| unavailable())?;
    active.push_back(task.abort_handle());
    if active.len() > 3
        && let Some(old) = active.pop_front()
    {
        old.abort();
    }
    Ok(local)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn matches_directory_and_feed_without_guessing_between_duplicates() {
        let found = serde_json::json!({"results":[
            {"collectionName":"Test","artistName":"A","feedUrl":"https://a.example/rss"},
            {"collectionName":"Test","artistName":"B","feedUrl":"https://b.example/rss"}
        ]});
        assert!(find_show(&found, "Test", "unknown").is_none());
        assert_eq!(
            find_show(&found, "test", "B").unwrap().domain(),
            Some("b.example")
        );
        let xml = br#"<rss><channel><item><title>One &amp; Two</title>
            <itunes:title><![CDATA[Another title]]></itunes:title>
            <enclosure type="audio/mpeg" url="https://pod.example/play?a=1&amp;b=2"/>
            </item><item><title>Two</title><enclosure type="video/mp4" url="https://pod.example/movie"/></item>
            </channel></rss>"#;
        for title in ["One & Two", "Another title"] {
            assert_eq!(
                enclosure(xml, title).unwrap().as_str(),
                "https://pod.example/play?a=1&b=2"
            );
        }
        assert!(enclosure(xml, "Two").is_none());
        assert!(enclosure(xml, "Missing").is_none());
    }
    #[test]
    fn relays_partial_audio_without_forwarding_publisher_cookies() {
        use http_body_util::BodyExt;
        let source = Response::builder()
            .status(206)
            .header(header::CONTENT_TYPE, "audio/mpeg")
            .header(header::CONTENT_LENGTH, "3")
            .header(header::CONTENT_RANGE, "bytes 4-6/7")
            .header(header::ACCEPT_RANGES, "bytes")
            .header(header::SET_COOKIE, "unused")
            .body(Body::from(vec![4u8, 5, 6]))
            .unwrap();
        let response = audio_response(reqwest::Response::from(source));
        assert_eq!(response.status(), StatusCode::PARTIAL_CONTENT);
        assert_eq!(response.headers()[header::CONTENT_RANGE], "bytes 4-6/7");
        assert!(response.headers().get(header::SET_COOKIE).is_none());
        let body = tauri::async_runtime::block_on(response.into_body().collect()).unwrap();
        assert_eq!(body.to_bytes().as_ref(), &[4, 5, 6]);
    }

    #[test]
    fn listener_rejects_unknown_paths_and_methods_before_any_lookup() {
        tauri::async_runtime::block_on(async {
            let url = serve(Url::parse("https://podcast.invalid/").unwrap())
                .await
                .unwrap();
            let client = reqwest::Client::builder().no_proxy().build().unwrap();
            assert_eq!(client.post(&url).send().await.unwrap().status(), 404);
            assert_eq!(
                client.get(format!("{url}x")).send().await.unwrap().status(),
                404
            );
        });
    }

    #[test]
    fn disallows_local_networks_and_unsafe_destinations() {
        for ip in [
            "127.0.0.1",
            "10.1.2.3",
            "169.254.169.254",
            "::1",
            "::ffff:192.168.1.2",
            "fc00::1",
        ] {
            assert!(!public_ip(ip.parse().unwrap()));
        }
        for url in [
            "file:///etc",
            "http://pod.example/audio",
            "https://user@pod.example",
            "https://127.0.0.1/",
            "https://pod.example:3000",
        ] {
            assert!(!public_url(&Url::parse(url).unwrap()));
        }
    }
}
