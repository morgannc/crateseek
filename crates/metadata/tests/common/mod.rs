#![allow(dead_code)]

use crateseek_metadata::{DiskCache, HttpClient, Release, TrackCandidate, TrackQuery};
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::sync::oneshot;
use tokio::task::JoinHandle;

#[derive(Debug, Clone)]
pub struct Response {
    pub status: u16,
    pub content_type: String,
    pub body: Vec<u8>,
    pub delay: Duration,
}

impl Response {
    pub fn json(body: &str) -> Self {
        Self {
            status: 200,
            content_type: "application/json".to_string(),
            body: body.as_bytes().to_vec(),
            delay: Duration::ZERO,
        }
    }

    pub fn bytes(body: &[u8]) -> Self {
        Self {
            status: 200,
            content_type: "application/octet-stream".to_string(),
            body: body.to_vec(),
            delay: Duration::ZERO,
        }
    }

    pub fn xml(body: &str) -> Self {
        Self {
            status: 200,
            content_type: "application/xml".to_string(),
            body: body.as_bytes().to_vec(),
            delay: Duration::ZERO,
        }
    }
}

struct Shared {
    response: Mutex<Response>,
    requests: AtomicUsize,
    user_agents: Mutex<Vec<String>>,
    times: Mutex<Vec<Instant>>,
}

pub struct TestServer {
    pub url: String,
    shared: Arc<Shared>,
    shutdown: Option<oneshot::Sender<()>>,
    handle: Option<JoinHandle<()>>,
}

impl TestServer {
    pub async fn start(response: Response) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
        let addr = listener.local_addr().expect("addr");
        let shared = Arc::new(Shared {
            response: Mutex::new(response),
            requests: AtomicUsize::new(0),
            user_agents: Mutex::new(Vec::new()),
            times: Mutex::new(Vec::new()),
        });
        let (tx, mut rx) = oneshot::channel();
        let loop_shared = Arc::clone(&shared);
        let handle = tokio::spawn(async move {
            loop {
                tokio::select! {
                    _ = &mut rx => break,
                    accepted = listener.accept() => {
                        let Ok((mut stream, _)) = accepted else { continue };
                        let mut buffer = Vec::new();
                        let mut temp = [0u8; 1024];
                        loop {
                            let read = match stream.read(&mut temp).await {
                                Ok(0) | Err(_) => 0,
                                Ok(n) => n,
                            };
                            if read == 0 {
                                break;
                            }
                            buffer.extend_from_slice(&temp[..read]);
                            if buffer.windows(4).any(|window| window == b"\r\n\r\n") {
                                break;
                            }
                            if buffer.len() > 64 * 1024 {
                                break;
                            }
                        }
                        let text = String::from_utf8_lossy(&buffer).to_string();
                        let user_agent = text
                            .lines()
                            .find_map(|line| {
                                let (name, value) = line.split_once(':')?;
                                if name.trim().eq_ignore_ascii_case("user-agent") {
                                    Some(value.trim().to_string())
                                } else {
                                    None
                                }
                            })
                            .unwrap_or_default();
                        loop_shared.requests.fetch_add(1, Ordering::SeqCst);
                        loop_shared
                            .user_agents
                            .lock()
                            .expect("ua lock")
                            .push(user_agent);
                        loop_shared
                            .times
                            .lock()
                            .expect("time lock")
                            .push(Instant::now());
                        let response = loop_shared.response.lock().expect("response lock").clone();
                        if !response.delay.is_zero() {
                            tokio::time::sleep(response.delay).await;
                        }
                        let reason = if response.status == 200 {
                            "OK"
                        } else {
                            "Error"
                        };
                        let head = format!(
                            "HTTP/1.1 {} {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                            response.status,
                            reason,
                            response.content_type,
                            response.body.len()
                        );
                        let _ = stream.write_all(head.as_bytes()).await;
                        let _ = stream.write_all(&response.body).await;
                        let _ = stream.flush().await;
                    }
                }
            }
        });
        Self {
            url: format!("http://{addr}"),
            shared,
            shutdown: Some(tx),
            handle: Some(handle),
        }
    }

    pub fn url(&self, path: &str) -> String {
        format!("{}{}", self.url, path)
    }

    pub fn set_response(&self, response: Response) {
        *self.shared.response.lock().expect("response lock") = response;
    }

    pub fn request_count(&self) -> usize {
        self.shared.requests.load(Ordering::SeqCst)
    }

    pub fn user_agents(&self) -> Vec<String> {
        self.shared.user_agents.lock().expect("ua lock").clone()
    }

    pub fn request_times(&self) -> Vec<Instant> {
        self.shared.times.lock().expect("time lock").clone()
    }

    pub async fn shutdown(mut self) {
        if let Some(tx) = self.shutdown.take() {
            let _ = tx.send(());
        }
        if let Some(handle) = self.handle.take() {
            let _ = handle.await;
        }
    }
}

struct RouterShared {
    routes: Mutex<Vec<(String, Response)>>,
    requests: Mutex<Vec<String>>,
}

pub struct RouterServer {
    pub url: String,
    shared: Arc<RouterShared>,
    shutdown: Option<oneshot::Sender<()>>,
    handle: Option<JoinHandle<()>>,
}

impl RouterServer {
    pub async fn start(routes: Vec<(&str, Response)>) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
        let addr = listener.local_addr().expect("addr");
        let routes: Vec<(String, Response)> = routes
            .into_iter()
            .map(|(pattern, response)| (pattern.to_string(), response))
            .collect();
        let shared = Arc::new(RouterShared {
            routes: Mutex::new(routes),
            requests: Mutex::new(Vec::new()),
        });
        let (tx, mut rx) = oneshot::channel();
        let loop_shared = Arc::clone(&shared);
        let handle = tokio::spawn(async move {
            loop {
                tokio::select! {
                    _ = &mut rx => break,
                    accepted = listener.accept() => {
                        let Ok((mut stream, _)) = accepted else { continue };
                        let mut buffer = Vec::new();
                        let mut temp = [0u8; 1024];
                        loop {
                            let read = match stream.read(&mut temp).await {
                                Ok(0) | Err(_) => 0,
                                Ok(n) => n,
                            };
                            if read == 0 {
                                break;
                            }
                            buffer.extend_from_slice(&temp[..read]);
                            if buffer.windows(4).any(|window| window == b"\r\n\r\n") {
                                break;
                            }
                            if buffer.len() > 64 * 1024 {
                                break;
                            }
                        }
                        let text = String::from_utf8_lossy(&buffer).to_string();
                        let target = text
                            .lines()
                            .next()
                            .and_then(|line| line.split_whitespace().nth(1))
                            .unwrap_or_default()
                            .to_string();
                        let path = target
                            .split('?')
                            .next()
                            .unwrap_or_default()
                            .to_string();
                        loop_shared
                            .requests
                            .lock()
                            .expect("requests lock")
                            .push(target.clone());
                        let response = {
                            let routes = loop_shared.routes.lock().expect("routes lock");
                            routes
                                .iter()
                                .find(|(pattern, _)| pattern == &target)
                                .or_else(|| {
                                    routes.iter().find(|(pattern, _)| {
                                        !pattern.contains('?') && pattern == &path
                                    })
                                })
                                .map(|(_, response)| response.clone())
                        };
                        let response = response.unwrap_or_else(|| Response {
                            status: 404,
                            content_type: "text/plain".to_string(),
                            body: b"not found".to_vec(),
                            delay: Duration::ZERO,
                        });
                        let reason = if response.status == 200 {
                            "OK"
                        } else {
                            "Error"
                        };
                        let head = format!(
                            "HTTP/1.1 {} {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                            response.status,
                            reason,
                            response.content_type,
                            response.body.len()
                        );
                        let _ = stream.write_all(head.as_bytes()).await;
                        let _ = stream.write_all(&response.body).await;
                        let _ = stream.flush().await;
                    }
                }
            }
        });
        Self {
            url: format!("http://{addr}"),
            shared,
            shutdown: Some(tx),
            handle: Some(handle),
        }
    }

    pub fn url(&self, path: &str) -> String {
        format!("{}{}", self.url, path)
    }

    pub fn request_targets(&self) -> Vec<String> {
        self.shared.requests.lock().expect("requests lock").clone()
    }

    pub fn request_count(&self) -> usize {
        self.shared.requests.lock().expect("requests lock").len()
    }

    pub async fn shutdown(mut self) {
        if let Some(tx) = self.shutdown.take() {
            let _ = tx.send(());
        }
        if let Some(handle) = self.handle.take() {
            let _ = handle.await;
        }
    }
}

pub fn fixture(name: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name);
    std::fs::read_to_string(path).expect("read fixture")
}

pub fn json_fixture(name: &str) -> Response {
    Response::json(&fixture(name))
}

pub fn xml_fixture(name: &str) -> Response {
    Response::xml(&fixture(name))
}

pub fn test_http(dir: &tempfile::TempDir) -> Arc<HttpClient> {
    Arc::new(
        HttpClient::with_options(
            DiskCache::new(dir.path()),
            Duration::from_secs(2),
            Duration::ZERO,
        )
        .expect("http"),
    )
}

pub fn sample_query() -> TrackQuery {
    TrackQuery {
        artist: Some("Daft Punk".to_string()),
        title: "One More Time".to_string(),
        album: Some("Discovery".to_string()),
        duration_secs: Some(320),
        isrc: Some("GBDUW0000059".to_string()),
    }
}

pub fn release(
    id: &str,
    title: &str,
    artist: &str,
    date: Option<&str>,
    genre: Option<&str>,
) -> Release {
    Release {
        id: id.into(),
        title: title.into(),
        artist: artist.into(),
        release_date: date.map(str::to_string),
        genre: genre.map(str::to_string),
        source: "test".into(),
        ..Default::default()
    }
}

pub fn candidate(id: &str, title: &str, artist: &str, isrc: Option<&str>) -> TrackCandidate {
    TrackCandidate {
        provider: "fake".into(),
        track_id: id.into(),
        title: title.into(),
        artist: artist.into(),
        isrc: isrc.map(str::to_string),
        ..Default::default()
    }
}

pub fn jpeg_bytes() -> Vec<u8> {
    vec![0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x10]
}

pub fn png_bytes() -> Vec<u8> {
    vec![0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00]
}
