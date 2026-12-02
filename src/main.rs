use std::net::SocketAddr;
use std::sync::Arc;

use axum::serve;
use tokio::runtime;

use nexora::config::Config;
use nexora::server;

fn server_config(c: &Config) -> server::Config {
    server::Config {
        host: c.bind.clone(),
        port: c.port,
        max_memory_gb: 256,
    }
}

fn main() {
    let cfg = Config::from_env();

    // Global state used by the WebSocket handlers to resolve sessions.
    let state = Arc::new(server::AppState::new(server_config(&cfg)));
    server::set_app_state(state.clone());

    // Build the router with the global app state, then convert it to a MakeService
    // that `axum::serve` can use. `with_state` takes the current state value
    // (Arc<AppState>) and returns a `Router<()>` (no missing state), which
    // exposes `into_make_service`.
    let make_service = server::router()
        .with_state(state)
        .into_make_service();

    let addr = SocketAddr::from((
        cfg
            .bind
            .parse::<std::net::IpAddr>()
            .unwrap_or_else(|e| panic!("invalid bind address '{}': {e}", cfg.bind)),
        cfg.port,
    ));

    println!(
        "NEXORA starting: bind={} port={} voice={}",
        cfg.bind, cfg.port, cfg.voice_enabled
    );

    runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .expect("failed to build runtime")
        .block_on(async {
            let listener = tokio::net::TcpListener::bind(&addr)
                .await
                .unwrap_or_else(|e| panic!("failed to bind {addr}: {e}"));
            println!("listening on http://{addr} (voice={})", cfg.voice_enabled);
            serve(listener, make_service)
                .await
                .unwrap_or_else(|e| panic!("server error: {e}"));
        });
}