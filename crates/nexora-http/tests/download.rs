//! Download tests for the centralized HTTP transport.
//!
//! The tests use a local HTTP server. The client only reaches it because the
//! test names the loopback host explicitly, which is the same opt-in an
//! operator needs for a private media host.

use std::net::SocketAddr;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use nexora_http::{DEFAULT_MAX_REDIRECTS, DownloadedMedia, HttpClientConfig, NexoraHttpClient};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

/// A minimal HTTP/1.1 server that answers every request with the same bytes.
struct TestServer {
    address: SocketAddr,
    connections: Arc<AtomicUsize>,
    handle: tokio::task::JoinHandle<()>,
}

impl TestServer {
    async fn start(response: Vec<u8>) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
        let address = listener.local_addr().expect("local address");
        let connections = Arc::new(AtomicUsize::new(0));
        let counter = Arc::clone(&connections);
        let handle = tokio::spawn(async move {
            loop {
                let Ok((mut socket, _)) = listener.accept().await else {
                    break;
                };
                counter.fetch_add(1, Ordering::SeqCst);
                let response = response.clone();
                tokio::spawn(async move {
                    let mut request = Vec::new();
                    let mut chunk = [0_u8; 1024];
                    loop {
                        match socket.read(&mut chunk).await {
                            Ok(0) => break,
                            Ok(read) => {
                                request.extend_from_slice(&chunk[..read]);
                                if request.windows(4).any(|window| window == b"\r\n\r\n") {
                                    break;
                                }
                            }
                            Err(_) => return,
                        }
                    }
                    let _ = socket.write_all(&response).await;
                    let _ = socket.flush().await;
                    let _ = socket.shutdown().await;
                });
            }
        });
        Self {
            address,
            connections,
            handle,
        }
    }

    /// Starts a server that redirects every request back to itself.
    async fn start_redirect_loop() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
        let address = listener.local_addr().expect("local address");
        let location = format!("http://127.0.0.1:{}/loop", address.port());
        let response = redirect_response(&location);
        let connections = Arc::new(AtomicUsize::new(0));
        let counter = Arc::clone(&connections);
        let handle = tokio::spawn(async move {
            loop {
                let Ok((mut socket, _)) = listener.accept().await else {
                    break;
                };
                counter.fetch_add(1, Ordering::SeqCst);
                let response = response.clone();
                tokio::spawn(async move {
                    let mut request = Vec::new();
                    let mut chunk = [0_u8; 1024];
                    loop {
                        match socket.read(&mut chunk).await {
                            Ok(0) => break,
                            Ok(read) => {
                                request.extend_from_slice(&chunk[..read]);
                                if request.windows(4).any(|window| window == b"\r\n\r\n") {
                                    break;
                                }
                            }
                            Err(_) => return,
                        }
                    }
                    let _ = socket.write_all(&response).await;
                    let _ = socket.flush().await;
                    let _ = socket.shutdown().await;
                });
            }
        });
        Self {
            address,
            connections,
            handle,
        }
    }

    fn url(&self, path: &str) -> String {
        format!("http://127.0.0.1:{}{path}", self.address.port())
    }

    fn connections(&self) -> usize {
        self.connections.load(Ordering::SeqCst)
    }
}

impl Drop for TestServer {
    fn drop(&mut self) {
        self.handle.abort();
    }
}

/// Builds a response with a fixed body.
fn ok_response(body: &str) -> Vec<u8> {
    format!(
        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
    .into_bytes()
}

/// Builds a redirect response.
fn redirect_response(location: &str) -> Vec<u8> {
    format!(
        "HTTP/1.1 302 Found\r\nLocation: {location}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
    )
    .into_bytes()
}

fn client(directory: &std::path::Path) -> NexoraHttpClient {
    NexoraHttpClient::new(
        HttpClientConfig::default()
            .with_private_host("127.0.0.1")
            .with_temp_dir(directory.to_path_buf()),
    )
    .expect("valid configuration")
}

#[tokio::test]
async fn a_body_is_streamed_into_a_temporary_file() {
    let directory = tempfile::tempdir().expect("temporary directory");
    let server = TestServer::start(ok_response("hello")).await;
    let media = client(directory.path())
        .download_to_temp(&server.url("/audio.mp3"))
        .await
        .expect("download succeeds");
    assert_eq!(media.length(), 5);
    assert!(media.path().starts_with(directory.path()));
    let stored = tokio::fs::read(media.path())
        .await
        .expect("the temporary file is readable");
    assert_eq!(stored, b"hello");
}

#[tokio::test]
async fn dropping_the_owner_removes_the_temporary_file() {
    let directory = tempfile::tempdir().expect("temporary directory");
    let server = TestServer::start(ok_response("hello")).await;
    let media = client(directory.path())
        .download_to_temp(&server.url("/audio.mp3"))
        .await
        .expect("download succeeds");
    let path = media.path().to_path_buf();
    assert!(path.exists());
    drop(media);
    assert!(!path.exists(), "the temporary file must be removed");
}

#[tokio::test]
async fn a_body_over_the_limit_is_refused_and_leaves_no_file() {
    let directory = tempfile::tempdir().expect("temporary directory");
    let server = TestServer::start(ok_response("hello world")).await;
    let limited = NexoraHttpClient::new(
        HttpClientConfig::default()
            .with_private_host("127.0.0.1")
            .with_temp_dir(directory.path().to_path_buf())
            .with_max_response_bytes(4),
    )
    .expect("valid configuration");
    let error = limited
        .download_to_temp(&server.url("/audio.mp3"))
        .await
        .expect_err("the body is larger than the limit");
    assert!(
        error
            .to_string()
            .contains("larger than the configured limit")
    );
    let leftovers = std::fs::read_dir(directory.path())
        .expect("the directory is readable")
        .count();
    assert_eq!(leftovers, 0, "a refused download must not leave a file");
}

#[tokio::test]
async fn a_private_target_is_refused_without_an_explicit_opt_in() {
    let server = TestServer::start(ok_response("hello")).await;
    let refused = NexoraHttpClient::new(HttpClientConfig::default()).expect("valid configuration");
    let error = refused
        .download_to_temp(&server.url("/audio.mp3"))
        .await
        .expect_err("the loopback target is refused");
    assert!(error.to_string().contains("private network targets"));
}

#[tokio::test]
async fn a_redirect_to_a_blocked_target_is_refused() {
    let directory = tempfile::tempdir().expect("temporary directory");
    let target = TestServer::start(ok_response("payload")).await;
    // `localhost` is refused by the policy, so the redirect must never reach
    // the server even though the server itself is reachable by address.
    let location = format!("http://localhost:{}/audio.mp3", target.address.port());
    let source = TestServer::start(redirect_response(&location)).await;
    let error = client(directory.path())
        .download_to_temp(&source.url("/audio.mp3"))
        .await
        .expect_err("the redirect target is refused");
    assert_eq!(
        target.connections(),
        0,
        "the blocked target must not be contacted"
    );
    assert!(error.to_string().contains("cannot reach the source"));
}

#[tokio::test]
async fn a_redirect_to_an_allowed_target_is_followed() {
    let directory = tempfile::tempdir().expect("temporary directory");
    let target = TestServer::start(ok_response("payload")).await;
    let source = TestServer::start(redirect_response(&target.url("/audio.mp3"))).await;
    let media = client(directory.path())
        .download_to_temp(&source.url("/audio.mp3"))
        .await
        .expect("the redirect is followed");
    let stored = tokio::fs::read(media.path())
        .await
        .expect("the temporary file is readable");
    assert_eq!(stored, b"payload");
}

#[tokio::test]
async fn a_redirect_loop_is_stopped() {
    let directory = tempfile::tempdir().expect("temporary directory");
    let server = TestServer::start_redirect_loop().await;
    let error = client(directory.path())
        .download_to_temp(&server.url("/loop"))
        .await
        .expect_err("the redirect loop is stopped");
    assert!(error.to_string().contains("refused the request"));
    assert!(
        server.connections() <= DEFAULT_MAX_REDIRECTS + 1,
        "the redirect limit must bound the number of requests"
    );
}

#[tokio::test]
async fn a_slow_source_is_abandoned() {
    let directory = tempfile::tempdir().expect("temporary directory");
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let address = listener.local_addr().expect("local address");
    let handle = tokio::spawn(async move {
        let Ok((mut socket, _)) = listener.accept().await else {
            return;
        };
        let mut request = Vec::new();
        let mut chunk = [0_u8; 1024];
        loop {
            match socket.read(&mut chunk).await {
                Ok(0) => break,
                Ok(read) => {
                    request.extend_from_slice(&chunk[..read]);
                    if request.windows(4).any(|window| window == b"\r\n\r\n") {
                        break;
                    }
                }
                Err(_) => return,
            }
        }
        // The headers are sent, the body never arrives.
        let _ = socket
            .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 64\r\n\r\n")
            .await;
        tokio::time::sleep(Duration::from_secs(30)).await;
    });
    let impatient = NexoraHttpClient::new(
        HttpClientConfig::default()
            .with_private_host("127.0.0.1")
            .with_temp_dir(directory.path().to_path_buf())
            .with_idle_timeout(Duration::from_millis(200)),
    )
    .expect("valid configuration");
    let error = impatient
        .download_to_temp(&format!("http://127.0.0.1:{}/audio.mp3", address.port()))
        .await
        .expect_err("the stalled source is abandoned");
    assert!(error.to_string().contains("stalled"));
    handle.abort();
}

#[tokio::test]
async fn a_persisted_path_outlives_the_owner() {
    let directory = tempfile::tempdir().expect("temporary directory");
    let server = TestServer::start(ok_response("hello")).await;
    let media: DownloadedMedia = client(directory.path())
        .download_to_temp(&server.url("/audio.mp3"))
        .await
        .expect("download succeeds");
    let path = media
        .into_persisted_path()
        .expect("the file can be persisted");
    assert!(path.exists());
    let _ = std::fs::remove_file(&path);
}

/// Builds a 200 response without a Content-Length so the body is enforced by
/// the streaming chunk reads rather than by the advertised-size shortcut.
fn ok_response_without_length(body: &str) -> Vec<u8> {
    format!("HTTP/1.1 200 OK\r\nConnection: close\r\n\r\n{body}").into_bytes()
}

#[tokio::test]
async fn an_over_limit_streamed_body_is_rejected_and_the_partial_file_is_deleted() {
    let directory = tempfile::tempdir().expect("temporary directory");
    let body = "x".repeat(4096);
    let server = TestServer::start(ok_response_without_length(&body)).await;
    let limited = NexoraHttpClient::new(
        HttpClientConfig::default()
            .with_private_host("127.0.0.1")
            .with_temp_dir(directory.path().to_path_buf())
            .with_max_response_bytes(16),
    )
    .expect("valid configuration");

    let error = limited
        .download_to_temp(&server.url("/audio.mp3"))
        .await
        .expect_err("the streamed body is larger than the limit");
    assert!(
        error
            .to_string()
            .contains("larger than the configured limit")
    );
    let leftovers = std::fs::read_dir(directory.path())
        .expect("the directory is readable")
        .count();
    assert_eq!(
        leftovers, 0,
        "the partial temporary file must be removed after a refused download"
    );
}

#[tokio::test]
async fn cancellation_removes_the_partial_temporary_file() {
    let directory = tempfile::tempdir().expect("temporary directory");
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let address = listener.local_addr().expect("local address");
    let stalled = tokio::spawn(async move {
        let Ok((mut socket, _)) = listener.accept().await else {
            return;
        };
        let mut request = Vec::new();
        let mut chunk = [0_u8; 1024];
        loop {
            match socket.read(&mut chunk).await {
                Ok(0) => break,
                Ok(read) => {
                    request.extend_from_slice(&chunk[..read]);
                    if request.windows(4).any(|window| window == b"\r\n\r\n") {
                        break;
                    }
                }
                Err(_) => return,
            }
        }
        let _ = socket
            .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 64\r\n\r\n")
            .await;
        tokio::time::sleep(Duration::from_secs(30)).await;
    });

    let client = client(directory.path());
    let target = format!("http://127.0.0.1:{}/audio.mp3", address.port());
    let task = tokio::spawn(async move { client.download_to_temp(&target).await });
    // Give the request time to create its temporary file, then cancel it.
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert_eq!(
        std::fs::read_dir(directory.path())
            .expect("the directory is readable")
            .count(),
        1,
        "the in-progress download owns a temporary file"
    );
    task.abort();
    let _ = task.await;
    tokio::time::sleep(Duration::from_millis(50)).await;
    let leftovers = std::fs::read_dir(directory.path())
        .expect("the directory is readable")
        .count();
    assert_eq!(leftovers, 0, "a cancelled download must leave no file");
    stalled.abort();
}
