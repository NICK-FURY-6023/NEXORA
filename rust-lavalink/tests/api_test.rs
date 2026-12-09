use rust_lavalink::api::models::*;
use rust_lavalink::error::LavalinkError;

#[test]
fn test_models_serialization() {
    // Test IdentifyPayload
    let payload = IdentifyPayload {
        server_id: "node1".to_string(),
        session_id: "main".to_string(),
        timeout: 30000,
        resumed: false,
    };
    let json = serde_json::to_string(&payload).unwrap();
    let deserialized: IdentifyPayload = serde_json::from_str(&json).unwrap();
    assert_eq!(payload.server_id, deserialized.server_id);
    assert_eq!(payload.session_id, deserialized.session_id);

    // Test ReadyPayload
    let ready = ReadyPayload {
        session_resumed: false,
        session_id: "main".to_string(),
        last_position: None,
        op_cache_size: 0,
    };
    let json = serde_json::to_string(&ready).unwrap();
    let deserialized: ReadyPayload = serde_json::from_str(&json).unwrap();
    assert_eq!(ready.session_resumed, deserialized.session_resumed);

    // Test ServerInfo
    let info = ServerInfo {
        version: "4.0.0".to_string(),
        resumable: true,
        resumption_timeout: 60,
        git: None,
        build_time: None,
        jvm: false,
    };
    let json = serde_json::to_string(&info).unwrap();
    let deserialized: ServerInfo = serde_json::from_str(&json).unwrap();
    assert_eq!(info.version, deserialized.version);
}

#[test]
fn test_error_types() {
    let err = LavalinkError::AuthFailed;
    let detail: rust_lavalink::error::ExceptionDetail = err.into();
    assert_eq!(detail.message, "Authentication failed");

    let err = LavalinkError::PlayerNotFound("guild123".to_string());
    assert!(err.to_string().contains("guild123"));
}

#[test]
fn test_config_loading() {
    let config = rust_lavalink::config::Config::default();
    assert!(config.validate().is_ok());

    let yaml = r#"
server:
  port: 8080
  password: "testpass"
"#;
    let config = rust_lavalink::config::Config::from_str(yaml).unwrap();
    assert_eq!(config.server.port, 8080);
    assert_eq!(config.server.password, "testpass");
}