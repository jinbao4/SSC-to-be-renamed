use http_body_util::Full;
use hyper::{
    Method, Request, Response, StatusCode,
    body::{Bytes, Incoming},
    server::conn::http1,
    service::service_fn,
};
use hyper_util::rt::TokioIo;
use std::{convert::Infallible, time::Duration};
use tokio::{net::TcpListener, time::timeout};

// WebKit's native HLS reader needs a network URL. Only expose this VOD
// playlist during startup, with an unguessable path and no proxy routes.
pub async fn serve(manifest: String) -> std::io::Result<String> {
    let listener = TcpListener::bind(("127.0.0.1", 0)).await?;
    let path = format!("/{}/audio.m3u8", uuid::Uuid::new_v4());
    let url = format!("http://{}{path}", listener.local_addr()?);
    let body = Bytes::from(manifest);
    tokio::spawn(async move {
        let _ = timeout(Duration::from_secs(90), async {
            while let Ok((socket, _)) = listener.accept().await {
                let service = service_fn(|req: Request<Incoming>| {
                    let response = if req.uri().path() == path
                        && matches!(*req.method(), Method::GET | Method::HEAD)
                    {
                        Response::builder()
                            .header("Content-Type", "application/vnd.apple.mpegurl")
                            .header("Cache-Control", "no-store")
                            .header("Content-Length", body.len())
                            .body(Full::new(if req.method() == Method::HEAD {
                                Bytes::new()
                            } else {
                                body.clone()
                            }))
                    } else {
                        Response::builder()
                            .status(StatusCode::NOT_FOUND)
                            .body(Full::default())
                    };
                    std::future::ready(Ok::<_, Infallible>(response.unwrap()))
                });
                let connection = http1::Builder::new()
                    .keep_alive(false)
                    .serve_connection(TokioIo::new(socket), service);
                let _ = timeout(Duration::from_secs(3), connection).await;
            }
        })
        .await;
    });
    Ok(url)
}

#[cfg(test)]
mod tests {
    #[test]
    fn serves_only_the_generated_playlist() {
        tauri::async_runtime::block_on(async {
            let url = super::serve("#EXTM3U\n".into()).await.unwrap();
            let client = reqwest::Client::builder().no_proxy().build().unwrap();
            let response = client.get(&url).send().await.unwrap();
            assert_eq!(
                response.headers()["content-type"],
                "application/vnd.apple.mpegurl"
            );
            assert_eq!(response.text().await.unwrap(), "#EXTM3U\n");
            assert_eq!(client.head(&url).send().await.unwrap().status(), 200);
            assert_eq!(
                client.get(format!("{url}x")).send().await.unwrap().status(),
                404
            );
        });
    }
}
