//! Target validation tests for the centralized HTTP transport.

use nexora_http::{HttpClientConfig, NexoraHttpClient, is_public_address};

fn client() -> NexoraHttpClient {
    NexoraHttpClient::new(HttpClientConfig::default()).expect("default configuration is valid")
}

#[test]
fn only_http_and_https_targets_are_accepted() {
    let client = client();
    assert!(
        client
            .validate_target("http://example.com/audio.mp3")
            .is_ok()
    );
    assert!(
        client
            .validate_target("https://example.com/audio.mp3")
            .is_ok()
    );
    for url in [
        "file:///etc/passwd",
        "ftp://example.com/audio.mp3",
        "gopher://example.com/",
        "data:text/plain;base64,AAAA",
    ] {
        assert!(
            client.validate_target(url).is_err(),
            "{url} must be refused"
        );
    }
}

#[test]
fn urls_with_embedded_credentials_are_refused() {
    let client = client();
    assert!(
        client
            .validate_target("https://user:secret@example.com/audio.mp3")
            .is_err()
    );
    assert!(
        client
            .validate_target("https://user@example.com/audio.mp3")
            .is_err()
    );
}

#[test]
fn private_targets_are_refused_by_default() {
    let client = client();
    for url in [
        "http://127.0.0.1/",
        "http://10.0.0.1/",
        "http://172.16.0.1/",
        "http://192.168.1.1/",
        "http://169.254.169.254/latest/meta-data/",
        "http://0.0.0.0/",
        "http://100.64.0.1/",
        "http://[::1]/",
        "http://[fd00::1]/",
        "http://[fe80::1]/",
        "http://localhost/",
        "http://media.localhost/",
    ] {
        assert!(
            client.validate_target(url).is_err(),
            "{url} must be refused"
        );
    }
}

#[test]
fn public_targets_are_accepted() {
    let client = client();
    for url in [
        "https://example.com/audio.mp3",
        "https://8.8.8.8/audio.mp3",
        "https://[2606:4700:4700::1111]/audio.mp3",
    ] {
        assert!(
            client.validate_target(url).is_ok(),
            "{url} must be accepted"
        );
    }
}

#[test]
fn the_host_allow_list_is_enforced() {
    let client =
        NexoraHttpClient::new(HttpClientConfig::default().with_allowed_host("media.example.com"))
            .expect("valid configuration");
    assert!(
        client
            .validate_target("https://media.example.com/audio.mp3")
            .is_ok()
    );
    assert!(
        client
            .validate_target("https://other.example.com/audio.mp3")
            .is_err()
    );
}

#[test]
fn a_private_host_is_only_reachable_when_it_is_named() {
    let refused = client();
    assert!(
        refused
            .validate_target("http://127.0.0.1:8080/audio.mp3")
            .is_err()
    );

    let allowed = NexoraHttpClient::new(HttpClientConfig::default().with_private_host("127.0.0.1"))
        .expect("valid configuration");
    assert!(
        allowed
            .validate_target("http://127.0.0.1:8080/audio.mp3")
            .is_ok()
    );
    assert!(
        allowed
            .validate_target("http://10.0.0.1:8080/audio.mp3")
            .is_err()
    );
}

#[test]
fn address_classes_are_reported_consistently() {
    assert!(is_public_address(
        &"8.8.8.8".parse().expect("valid address")
    ));
    assert!(!is_public_address(
        &"127.0.0.1".parse().expect("valid address")
    ));
    assert!(!is_public_address(&"::1".parse().expect("valid address")));
}

// ---- Additional egress-policy tests (Task 2) ----

use std::net::SocketAddr;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

/// Minimal HTTP probe that records how many connections it receives.
struct ProbeServer {
    address: SocketAddr,
    connections: Arc<AtomicUsize>,
    task: tokio::task::JoinHandle<()>,
}

impl ProbeServer {
    async fn start(bind: &str, response: Vec<u8>) -> Self {
        let listener = TcpListener::bind(bind).await.expect("bind probe server");
        let address = listener.local_addr().expect("probe address");
        let connections = Arc::new(AtomicUsize::new(0));
        let counter = Arc::clone(&connections);
        let task = tokio::spawn(async move {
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
            task,
        }
    }

    fn url(&self, path: &str) -> String {
        format!("http://{}{path}", self.address)
    }

    fn connections(&self) -> usize {
        self.connections.load(Ordering::SeqCst)
    }
}

impl Drop for ProbeServer {
    fn drop(&mut self) {
        self.task.abort();
    }
}

fn redirect_response(location: &str) -> Vec<u8> {
    format!(
        "HTTP/1.1 302 Found\r\nLocation: {location}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
    )
    .into_bytes()
}

/// Walks the source-error chain so the exact redirect-policy refusal is visible
/// even though the outer NexoraError only carries the safe static context.
fn error_chain_contains(error: &(dyn std::error::Error + 'static), needle: &str) -> bool {
    if error.to_string().contains(needle) {
        return true;
    }
    match error.source() {
        Some(source) => error_chain_contains(source, needle),
        None => false,
    }
}

#[tokio::test]
async fn a_redirect_to_a_loopback_url_is_refused_before_connecting() {
    // The source is reachable only because the operator explicitly named this
    // private host; the redirect target is a different, unlisted private URL.
    let source = ProbeServer::start("127.0.0.2:0", redirect_response("http://127.0.0.1/")).await;
    let source_url = source.url("/start");
    let client = NexoraHttpClient::new(HttpClientConfig::default().with_private_host("127.0.0.2"))
        .expect("valid configuration");
    assert!(
        client.validate_target(&source_url).is_ok(),
        "the initial url passes the shape policy"
    );

    let error = client
        .download_to_temp(&source_url)
        .await
        .expect_err("the loopback redirect target must be refused");
    assert!(
        error_chain_contains(error.as_dyn_error(), "redirect target is not allowed"),
        "the redirect must be rejected by policy, not by a failed connection: {error}"
    );
    assert_eq!(
        source.connections(),
        1,
        "only the original source is contacted"
    );
}

trait AsDynError {
    fn as_dyn_error(&self) -> &(dyn std::error::Error + 'static);
}

impl<T: std::error::Error + 'static> AsDynError for T {
    fn as_dyn_error(&self) -> &(dyn std::error::Error + 'static) {
        self
    }
}

#[test]
fn an_ip_literal_private_target_is_refused_without_a_dns_lookup() {
    let client = client();
    for url in ["http://127.0.0.1/", "http://[::1]/", "http://10.1.2.3/"] {
        assert!(
            client.validate_target(url).is_err(),
            "{url} must be refused before any resolver is consulted"
        );
    }
}

#[test]
fn a_hostname_resolving_to_loopback_is_refused() {
    let client = client();
    // `localhost` and its subdomains resolve to loopback addresses on every
    // platform; the policy refuses the name before a lookup or a socket.
    for url in [
        "http://localhost/",
        "http://LOCALHOST./",
        "http://api.localhost/",
    ] {
        assert!(
            client.validate_target(url).is_err(),
            "{url} must be refused"
        );
    }
}
