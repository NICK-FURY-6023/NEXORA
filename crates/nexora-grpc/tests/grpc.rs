use nexora_grpc::GrpcAuthenticator;
use nexora_grpc::nexora::session_service_client::SessionServiceClient;
use nexora_grpc::nexora::{AudioFormat, CreateSessionRequest, PlayCommand, SessionRequest};
use nexora_session::SessionManager;
use std::sync::Arc;
use tonic::service::interceptor::InterceptedService;
use tonic::transport::Server;

#[tokio::test]
async fn grpc_session_lifecycle_works() {
    let sessions = Arc::new(SessionManager::new());
    let service = nexora_grpc::NexoraGrpcService::new(sessions.clone());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(async move {
        Server::builder()
            .add_service(
                nexora_grpc::nexora::session_service_server::SessionServiceServer::new(service),
            )
            .serve_with_incoming(tokio_stream::wrappers::TcpListenerStream::new(listener))
            .await
            .unwrap();
    });

    let mut client = SessionServiceClient::connect(format!("http://{address}"))
        .await
        .unwrap();
    let created = client
        .create_session(CreateSessionRequest {
            application: "test-bot".into(),
            version: "1.0.0".into(),
            output: Some(AudioFormat {
                sample_rate: 48_000,
                channels: 2,
                codec: "opus".into(),
            }),
        })
        .await
        .unwrap()
        .into_inner();
    assert_eq!(created.status, "created");

    client
        .play(PlayCommand {
            session_id: created.session_id.clone(),
            track_id: "track_1".into(),
            start_position_ms: 0,
        })
        .await
        .unwrap();

    let state = client
        .get_session(SessionRequest {
            session_id: created.session_id,
        })
        .await
        .unwrap()
        .into_inner();
    assert_eq!(state.status, "playing");
}

/// Starts a gRPC server that requires the given credential.
async fn start_authenticated_server(credential: &str) -> String {
    let sessions = Arc::new(SessionManager::new());
    let service = nexora_grpc::NexoraGrpcService::new(sessions);
    let authenticator = GrpcAuthenticator::with_credential(credential.to_owned());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(async move {
        let service = InterceptedService::new(
            nexora_grpc::nexora::session_service_server::SessionServiceServer::new(service),
            move |request: tonic::Request<()>| {
                authenticator.check(&request)?;
                Ok(request)
            },
        );
        Server::builder()
            .add_service(service)
            .serve_with_incoming(tokio_stream::wrappers::TcpListenerStream::new(listener))
            .await
            .unwrap();
    });
    format!("http://{address}")
}

fn create_request() -> CreateSessionRequest {
    CreateSessionRequest {
        application: "test-bot".into(),
        version: "1.0.0".into(),
        output: Some(AudioFormat {
            sample_rate: 48_000,
            channels: 2,
            codec: "opus".into(),
        }),
    }
}

#[tokio::test]
async fn a_grpc_call_without_the_credential_is_refused() {
    let address = start_authenticated_server("secret").await;
    let mut client = SessionServiceClient::connect(address).await.unwrap();

    let error = client
        .create_session(create_request())
        .await
        .expect_err("a call without the credential must fail");
    assert_eq!(error.code(), tonic::Code::Unauthenticated);
}

#[tokio::test]
async fn a_grpc_call_with_the_wrong_credential_is_refused() {
    let address = start_authenticated_server("secret").await;
    let mut client = SessionServiceClient::connect(address).await.unwrap();

    let error = client
        .create_session(create_request())
        .await
        .expect_err("a call with a wrong credential must fail");
    assert_eq!(error.code(), tonic::Code::Unauthenticated);
}

#[tokio::test]
async fn a_grpc_call_with_the_credential_is_accepted() {
    let address = start_authenticated_server("secret").await;
    let mut client = SessionServiceClient::connect(address).await.unwrap();

    let mut request = tonic::Request::new(create_request());
    let credential = tonic::metadata::MetadataValue::try_from("Bearer secret").unwrap();
    request.metadata_mut().insert("authorization", credential);

    let created = client
        .create_session(request)
        .await
        .expect("a call with the credential must succeed")
        .into_inner();
    assert_eq!(created.status, "created");
}
