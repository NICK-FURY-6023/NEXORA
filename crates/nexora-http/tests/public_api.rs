//! Public-surface regression tests for the centralized HTTP transport.
//!
//! These tests prove that no `reqwest` type is part of the crate's public API
//! and that every public handle is safe to move across threads. The `reqwest`
//! client and response stay private fields inside [`NexoraHttpClient`].

use std::fs;
use std::path::Path;

use nexora_http::{
    DEFAULT_CONNECT_TIMEOUT, DEFAULT_IDLE_TIMEOUT, DEFAULT_MAX_REDIRECTS,
    DEFAULT_MAX_RESPONSE_BYTES, DEFAULT_REQUEST_TIMEOUT, DownloadedMedia, HostPolicy,
    HttpClientConfig, NexoraHttpClient, is_public_address,
};

fn assert_send_sync<T: Send + Sync>() {}

#[test]
fn every_public_handle_is_send_and_sync() {
    assert_send_sync::<NexoraHttpClient>();
    assert_send_sync::<HttpClientConfig>();
    assert_send_sync::<DownloadedMedia>();
    assert_send_sync::<HostPolicy>();
}

#[test]
fn public_items_never_name_reqwest_types() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    for relative in ["src/lib.rs", "src/policy.rs", "src/resolver.rs"] {
        let source = fs::read_to_string(root.join(relative)).expect("source is readable");
        for line in source.lines() {
            let trimmed = line.trim_start();
            if trimmed.starts_with("pub ") && trimmed.contains("reqwest") {
                panic!("public API leaks a reqwest type in {relative}: {line}");
            }
        }
    }
}

#[test]
fn the_documented_defaults_are_publicly_observable() {
    assert!(DEFAULT_CONNECT_TIMEOUT.as_secs() > 0);
    assert!(DEFAULT_REQUEST_TIMEOUT.as_secs() > 0);
    assert!(DEFAULT_IDLE_TIMEOUT.as_secs() > 0);
    const { assert!(DEFAULT_MAX_RESPONSE_BYTES > 0) };
    const { assert!(DEFAULT_MAX_REDIRECTS > 0) };
    assert!(is_public_address(
        &"8.8.8.8".parse().expect("valid address")
    ));
}
