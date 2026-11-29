use std::collections::HashMap;
use std::env;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;

use clap::Parser;
use nexora_audio_types::AudioCodec;
use nexora_config::{NexoraConfig, resolve_password};
use nexora_error::NexoraResult;
use nexora_grpc::GrpcAuthenticator;
use nexora_grpc::NexoraGrpcService;
use nexora_grpc::nexora::session_service_server::SessionServiceServer;
use nexora_server::{
    AppState, RuntimeMetrics, build_router, load_sessions, register_builtin_sources, save_sessions,
};
use nexora_session::NexoraSessionManager;
use nexora_source_framework::{
    AuthorizedHttpAdapter, LocalMediaAdapter, PublicRadioAdapter, RadioStation, SourceRegistry,
};
use nexora_source_universal::PLATFORM_IDS;
use nexora_source_universal::oauth::TokenStore;
use nexora_telemetry::init_tracing;
use tokio_stream::wrappers::TcpListenerStream;
use tonic::service::interceptor::InterceptedService;
use tonic::transport::Server;

#[derive(Debug, Parser)]
#[command(name = "nexora-server", version, about = "NEXORA hosted audio server")]
struct Args {
    #[arg(long)]
    config: Option<PathBuf>,

    #[arg(long)]
    host: Option<String>,

    #[arg(long)]
    port: Option<u16>,

    #[arg(long, default_value_t = 9090)]
    grpc_port: u16,

    #[arg(long)]
    password: Option<String>,

    #[arg(long)]
    media_root: Option<PathBuf>,

    #[arg(long)]
    session_snapshot: Option<PathBuf>,

    #[arg(long, default_value = "info")]
    log_filter: String,
}

fn main() -> NexoraResult<()> {
    let mut args = Args::parse();
    let mut config = NexoraConfig::load(args.config.as_deref())?;
    if let Some(host) = args.host.take() {
        config.server.host = host;
    }
    if let Some(port) = args.port {
        config.server.port = port;
    }
    // The runtime follows the worker count the configuration settled on, so
    // the machine decides how many threads run unless the operator says
    // otherwise.
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(config.engine.worker_threads)
        .enable_all()
        .build()
        .map_err(|error| {
            nexora_error::NexoraError::service_with_source("cannot start the async runtime", error)
        })?;
    runtime.block_on(run(args, config))
}

async fn run(args: Args, config: NexoraConfig) -> NexoraResult<()> {
    let _telemetry = init_tracing(&args.log_filter)?;

    let sources = SourceRegistry::new();
    if let Some(root) = args.media_root.or_else(|| {
        let path = PathBuf::from("./data/media");
        path.is_dir().then_some(path)
    }) && let Ok(adapter) = LocalMediaAdapter::new(root)
    {
        let _ = sources.register(Box::new(adapter));
    }
    if let Ok(adapter) = PublicRadioAdapter::new(Vec::<RadioStation>::new()) {
        let _ = sources.register(Box::new(adapter));
    }
    let _ = sources.register(Box::new(AuthorizedHttpAdapter));

    // The provider adapters need their own tokens; a provider without one
    // still registers so the rest of the surface stays reachable.
    let mut tokens = TokenStore::new();
    for provider in PLATFORM_IDS {
        let variable = format!("NEXORA_TOKEN_{}", provider.replace('-', "_").to_uppercase());
        if let Ok(token) = env::var(&variable)
            && !token.is_empty()
        {
            tokens.put(provider, token);
        }
    }
    register_builtin_sources(&sources, Arc::new(tokens));

    let password = resolve_password(args.password.clone(), |name| env::var(name).ok(), || None)?;

    // A server that listens on a network interface needs a credential the
    // operator chose. A credential that was generated on the first run lives
    // in a private file, so the operator has to look it up before a client
    // can use it; that is fine for a loopback server and not for a public
    // one.
    let explicit_credential = args.password.is_some()
        || env::var("NEXORA_SERVER_PASSWORD")
            .ok()
            .filter(|value| !value.is_empty())
            .is_some();
    if !config.server.is_loopback() && !explicit_credential {
        return Err(nexora_error::NexoraError::config(
            "a server that listens on a network address needs an explicit credential; \
             set NEXORA_SERVER_PASSWORD or pass --password",
        ));
    }

    let sessions = match args.session_snapshot.as_deref() {
        Some(path) => load_sessions(path).await?,
        None => nexora_server::session_manager(config.engine.max_sessions)?,
    };
    // The plugins live in a configured directory: a `<name>.wasm` module with
    // a `<name>.json` manifest beside it.
    let mut plugins: HashMap<String, nexora_server::LoadedPlugin> = HashMap::new();
    if let Some(directory) = config.plugins.directory.as_ref().map(PathBuf::from) {
        for plugin in nexora_server::load_plugins(&directory).await {
            tracing::info!(name = %plugin.manifest.name, "plugin loaded");
            plugins.insert(plugin.manifest.name.clone(), plugin);
        }
    }
    let state = AppState {
        sessions: sessions.clone(),
        nexora_sessions: Arc::new(NexoraSessionManager::new()),
        sources: Arc::new(sources),
        password: password.clone(),
        metrics: Arc::new(RuntimeMetrics::default()),
        audio: Arc::new(tokio::sync::RwLock::new(HashMap::new())),
        voice_sockets: Arc::new(tokio::sync::RwLock::new(HashMap::new())),
        raw_streaming: config.audio.raw_streaming,
        plugins: Arc::new(tokio::sync::RwLock::new(plugins)),
    };

    // The sources' health is watched so a change reaches the clients.
    let _health_watch = nexora_server::spawn_source_health_watch(state.clone());

    let grpc_address: SocketAddr = format!("{}:{}", config.server.host, args.grpc_port)
        .parse()
        .map_err(|_| nexora_error::NexoraError::invalid_input("invalid gRPC bind address"))?;
    let grpc_sessions = sessions.clone();
    // The gRPC surface uses the same credential as the REST surface, so a
    // client cannot reach the session state through an unauthenticated port.
    let grpc_authenticator = match password.as_deref() {
        Some(credential) => GrpcAuthenticator::with_credential(credential.to_owned()),
        None => GrpcAuthenticator::open(),
    };
    tokio::spawn(async move {
        let listener = match tokio::net::TcpListener::bind(grpc_address).await {
            Ok(listener) => listener,
            Err(error) => {
                tracing::error!(%error, %grpc_address, "cannot bind gRPC address");
                return;
            }
        };
        let service = InterceptedService::new(
            SessionServiceServer::new(NexoraGrpcService::new(grpc_sessions)),
            move |request: tonic::Request<()>| {
                grpc_authenticator.check(&request)?;
                Ok(request)
            },
        );
        if let Err(error) = Server::builder()
            .add_service(service)
            .serve_with_incoming(TcpListenerStream::new(listener))
            .await
        {
            tracing::error!(%error, "gRPC server failed");
        }
    });

    let address: SocketAddr = format!("{}:{}", config.server.host, config.server.port)
        .parse()
        .map_err(|_| nexora_error::NexoraError::invalid_input("invalid bind address"))?;
    let listener = tokio::net::TcpListener::bind(address)
        .await
        .map_err(|error| {
            nexora_error::NexoraError::io_with_source("cannot bind server address", error)
        })?;

    tracing::info!(%address, %grpc_address, codec = %AudioCodec::Opus, "nexora server listening");
    axum::serve(listener, build_router(state.clone()))
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
        })
        .await
        .map_err(|error| nexora_error::NexoraError::service_with_source("server failed", error))?;

    if let Some(path) = args.session_snapshot.as_deref() {
        save_sessions(path, &state.sessions).await?;
    }
    Ok(())
}
