use std::env;
use std::fs;
use std::net::IpAddr;
use std::path::{Path, PathBuf};
use std::str::FromStr;

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use figment::Figment;
use figment::providers::{Format, Serialized, Toml};
use nexora_error::{NexoraError, NexoraResult};
use serde::{Deserialize, Serialize};

/// OS-appropriate private config directory for generated credentials.
fn private_config_dir() -> Option<PathBuf> {
    if cfg!(windows) {
        env::var_os("APPDATA")
            .map(PathBuf::from)
            .map(|path| path.join("nexora"))
    } else {
        env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| {
                env::var_os("HOME")
                    .map(PathBuf::from)
                    .map(|p| p.join(".config"))
            })
            .map(|path| path.join("nexora"))
    }
}

/// Generates, stores and returns a first-run API credential.
///
/// The value is generated with the OS CSPRNG and stored base64url-encoded in
/// a private config directory. On unix the directory is mode 0700 and the
/// file mode 0600. An existing credential file is read instead of overwritten.
fn is_valid_generated_credential(value: &str) -> bool {
    value.len() == 43
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_')
}

pub fn generate_first_run_credential<F>(dir_getter: F) -> NexoraResult<(String, PathBuf)>
where
    F: FnOnce() -> Option<PathBuf>,
{
    let dir = dir_getter()
        .or_else(private_config_dir)
        .ok_or_else(|| NexoraError::config("no private config directory is available"))?;
    fs::create_dir_all(&dir)
        .map_err(|_| NexoraError::service("cannot create the private config directory"))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&dir, fs::Permissions::from_mode(0o700))
            .map_err(|_| NexoraError::service("cannot secure the private config directory"))?;
    }
    let path = dir.join("credential");
    // Reuse a stored credential before touching the CSPRNG: a valid credential
    // must keep working even when the sandbox has no entropy available.
    match fs::symlink_metadata(&path) {
        Ok(metadata) if !metadata.file_type().is_file() => {
            return Err(NexoraError::config(
                "the credential path is not a regular file",
            ));
        }
        Ok(_) => {
            let stored = fs::read_to_string(&path)
                .map_err(|_| NexoraError::service("cannot read the stored credential"))?;
            let stored = stored.trim();
            if !is_valid_generated_credential(stored) {
                return Err(NexoraError::config(
                    "the stored credential is not a valid generated credential",
                ));
            }
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                fs::set_permissions(&path, fs::Permissions::from_mode(0o600))
                    .map_err(|_| NexoraError::service("cannot secure the stored credential"))?;
            }
            return Ok((stored.to_owned(), path));
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(_) => return Err(NexoraError::service("cannot inspect the stored credential")),
    }

    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes)
        .map_err(|_| NexoraError::service("cannot generate a secure credential"))?;
    let password = URL_SAFE_NO_PAD.encode(bytes);

    // Create with the final mode already set: no world-readable window and no
    // silent chmod failure. `create_new` also refuses a pre-existing symlink.
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options
        .open(&path)
        .map_err(|_| NexoraError::service("cannot create the generated credential"))?;
    {
        use std::io::Write;
        file.write_all(password.as_bytes())
            .map_err(|_| NexoraError::service("cannot store the generated credential"))?;
        file.sync_all()
            .map_err(|_| NexoraError::service("cannot flush the generated credential"))?;
    }
    Ok((password, path))
}

/// Resolves the API password from CLI, environment, or a generated first-run
/// credential. The server never runs without authentication.
pub fn resolve_password<F, G>(
    cli: Option<String>,
    env_getter: F,
    dir_getter: G,
) -> NexoraResult<Option<String>>
where
    F: Fn(&str) -> Option<String>,
    G: FnOnce() -> Option<PathBuf>,
{
    let supplied = cli
        .or_else(|| env_getter("NEXORA_SERVER_PASSWORD"))
        .filter(|value| !value.is_empty());
    if supplied.is_some() {
        return Ok(supplied);
    }
    let (password, _) = generate_first_run_credential(dir_getter)?;
    Ok(Some(password))
}

/// Complete NEXORA service configuration.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct NexoraConfig {
    /// Network server settings.
    pub server: ServerConfig,
    /// Processing engine settings.
    pub engine: EngineConfig,
    /// Audio defaults.
    pub audio: AudioConfig,
    /// Cache settings.
    pub cache: CacheConfig,
    /// Cluster settings.
    pub cluster: ClusterConfig,
    /// Plugin settings.
    pub plugins: PluginsConfig,
}

/// The facts about the machine the engine runs on.
///
/// The profile is a starting point for the configuration, not a decision: a
/// configuration file, an environment variable or a command line argument
/// always wins over what the machine reports.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MachineProfile {
    /// The number of hardware threads the process may use.
    pub cpu_threads: usize,
    /// The physical memory of the machine in mebibytes.
    ///
    /// The value is `None` when the operating system does not report it.
    pub total_memory_mb: Option<usize>,
    /// The operating system the engine runs on.
    pub operating_system: String,
}

impl MachineProfile {
    /// Reads the facts the operating system reports.
    ///
    /// Detection never fails: a machine that reports nothing usable falls
    /// back to one thread and no memory figure, and the built-in defaults
    /// stay in place.
    pub fn detect() -> Self {
        let cpu_threads = std::thread::available_parallelism()
            .map(|value| value.get())
            .unwrap_or(1);
        let total_memory_mb = detect_total_memory_mb();
        Self {
            cpu_threads,
            total_memory_mb,
            operating_system: std::env::consts::OS.to_owned(),
        }
    }
}

/// Reads the physical memory of the machine in mebibytes.
fn detect_total_memory_mb() -> Option<usize> {
    let mut system = sysinfo::System::new().ok()?;
    system.refresh_memory();
    let bytes = system.total_memory();
    if bytes == 0 {
        return None;
    }
    usize::try_from(bytes / (1024 * 1024)).ok()
}

/// Network server configuration.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ServerConfig {
    /// Address on which the server listens.
    pub host: String,
    /// TCP port on which the server listens.
    pub port: u16,
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self {
            host: "127.0.0.1".to_owned(),
            port: 8080,
        }
    }
}

impl ServerConfig {
    /// Whether the configured address only reaches this machine.
    ///
    /// A server that listens on a loopback address is not reachable from the
    /// network, so it does not need the extra care a public server needs.
    pub fn is_loopback(&self) -> bool {
        is_loopback_host(&self.host)
    }
}

/// Whether a host address only reaches this machine.
///
/// A host name is treated as a remote address, because a name can resolve to
/// any address.
pub fn is_loopback_host(host: &str) -> bool {
    let host = host.trim();
    let host = host
        .strip_prefix('[')
        .and_then(|value| value.strip_suffix(']'))
        .unwrap_or(host);
    if host.eq_ignore_ascii_case("localhost") {
        return true;
    }
    match host.parse::<IpAddr>() {
        Ok(address) => address.is_loopback(),
        Err(_) => false,
    }
}

/// Processing engine configuration.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct EngineConfig {
    /// Number of worker threads used by the engine.
    pub worker_threads: usize,
    /// Maximum number of concurrent sessions.
    pub max_sessions: usize,
}

impl Default for EngineConfig {
    fn default() -> Self {
        Self {
            worker_threads: 4,
            max_sessions: 100,
        }
    }
}

/// Audio configuration.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AudioConfig {
    /// Codec selected when a stream does not specify one.
    pub default_codec: String,
    /// Sample rate in hertz.
    pub sample_rate: u32,
    /// Number of audio channels.
    pub channels: u16,
    /// Whether the raw PCM streaming endpoint is served.
    ///
    /// The endpoint hands the decoded audio to the client, which is a lot of
    /// bandwidth, so it stays off unless it is asked for.
    pub raw_streaming: bool,
}

impl Default for AudioConfig {
    fn default() -> Self {
        Self {
            default_codec: "opus".to_owned(),
            sample_rate: 48_000,
            channels: 2,
            raw_streaming: false,
        }
    }
}

/// Cache configuration.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CacheConfig {
    /// Whether caching is enabled.
    pub enabled: bool,
    /// Maximum cache memory in mebibytes.
    pub max_memory_mb: usize,
}

impl Default for CacheConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            max_memory_mb: 128,
        }
    }
}

/// Cluster configuration.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ClusterConfig {
    /// Whether cluster mode is enabled.
    pub enabled: bool,
    /// Role assigned to this instance.
    pub role: String,
}

impl Default for ClusterConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            role: "standalone".to_owned(),
        }
    }
}

/// Plugin configuration.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PluginsConfig {
    /// Whether plugins are enabled.
    pub enabled: bool,
    /// Whether plugins run in a sandbox.
    pub sandbox: bool,
    /// The directory the plugins are loaded from.
    ///
    /// A plugin is a `<name>.wasm` module with a `<name>.json` manifest
    /// beside it. Without a directory the server runs no plugins.
    pub directory: Option<String>,
}

impl Default for PluginsConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            sandbox: true,
            directory: None,
        }
    }
}

impl NexoraConfig {
    /// The configuration the machine itself suggests.
    ///
    /// The built-in defaults are the starting point. The detection replaces
    /// the values that depend on the machine: the worker count follows the
    /// number of hardware threads, the session limit follows the worker
    /// count, and the cache size follows the physical memory.
    ///
    /// The values are clamped so a very large or very small machine still
    /// gets a usable configuration.
    pub fn detected() -> Self {
        let profile = MachineProfile::detect();
        Self::detected_for(&profile)
    }

    /// The detected configuration for a known machine profile.
    pub fn detected_for(profile: &MachineProfile) -> Self {
        let mut config = Self::default();
        let threads = profile.cpu_threads.max(1);
        config.engine.worker_threads = threads;
        // Twenty-five sessions per worker keeps the scheduler busy without
        // letting one machine hold an unbounded number of sessions.
        config.engine.max_sessions = (threads * 25).clamp(25, 2_000);
        if let Some(memory) = profile.total_memory_mb {
            // A quarter of the physical memory, inside documented bounds.
            config.cache.max_memory_mb = (memory / 4).clamp(64, 4_096);
        }
        config
    }

    /// Loads defaults, an optional TOML file, and explicit environment variable
    /// overrides.
    ///
    /// Environment variables use the `NEXORA_` prefix and `__` separator, for
    /// example `NEXORA_SERVER__PORT`.
    pub fn load(path: Option<&Path>) -> NexoraResult<Self> {
        Self::load_with_env_getter(path, &|name| env::var(name).ok())
    }

    fn load_with_env_getter<F>(path: Option<&Path>, getter: &F) -> NexoraResult<Self>
    where
        F: Fn(&str) -> Option<String>,
    {
        // The order is the built-in defaults, then what the machine reports,
        // then the configuration file, then the environment.
        let mut figment = Figment::from(Serialized::defaults(Self::default()))
            .merge(Serialized::defaults(Self::detected()));

        if let Some(path) = path {
            figment = figment.merge(Toml::file(path));
        }

        let mut config = figment.extract::<Self>().map_err(|error| {
            NexoraError::config_with_source("failed to load configuration", error)
        })?;
        apply_env_overrides(&mut config, getter)?;
        config.validate()?;

        Ok(config)
    }

    /// Validates all configuration values.
    pub fn validate(&self) -> NexoraResult<()> {
        if self.server.port == 0 {
            return Err(NexoraError::config("server.port must be greater than zero"));
        }

        if self.engine.worker_threads == 0 {
            return Err(NexoraError::config(
                "engine.worker_threads must be greater than zero",
            ));
        }

        if self.engine.max_sessions == 0 {
            return Err(NexoraError::config(
                "engine.max_sessions must be greater than zero",
            ));
        }

        if !(8_000..=192_000).contains(&self.audio.sample_rate) {
            return Err(NexoraError::config(
                "audio.sample_rate must be between 8000 and 192000",
            ));
        }

        if !(1..=8).contains(&self.audio.channels) {
            return Err(NexoraError::config(
                "audio.channels must be between 1 and 8",
            ));
        }

        if self.cache.max_memory_mb == 0 {
            return Err(NexoraError::config(
                "cache.max_memory_mb must be greater than zero",
            ));
        }

        Ok(())
    }
}

fn apply_env_string<F>(getter: &F, name: &str, target: &mut String)
where
    F: Fn(&str) -> Option<String>,
{
    if let Some(value) = getter(name) {
        *target = value;
    }
}

fn apply_env_value<T, F>(
    getter: &F,
    name: &str,
    target: &mut T,
    invalid_context: &'static str,
) -> NexoraResult<()>
where
    T: FromStr,
    F: Fn(&str) -> Option<String>,
{
    if let Some(value) = getter(name) {
        *target = value
            .parse::<T>()
            .map_err(|_| NexoraError::config(invalid_context))?;
    }

    Ok(())
}

fn apply_env_overrides<F>(config: &mut NexoraConfig, getter: &F) -> NexoraResult<()>
where
    F: Fn(&str) -> Option<String>,
{
    apply_env_string(getter, "NEXORA_SERVER__HOST", &mut config.server.host);
    apply_env_value(
        getter,
        "NEXORA_SERVER__PORT",
        &mut config.server.port,
        "NEXORA_SERVER__PORT must be a valid port number",
    )?;
    apply_env_value(
        getter,
        "NEXORA_ENGINE__WORKER_THREADS",
        &mut config.engine.worker_threads,
        "NEXORA_ENGINE__WORKER_THREADS must be a valid integer",
    )?;
    apply_env_value(
        getter,
        "NEXORA_ENGINE__MAX_SESSIONS",
        &mut config.engine.max_sessions,
        "NEXORA_ENGINE__MAX_SESSIONS must be a valid integer",
    )?;
    apply_env_string(
        getter,
        "NEXORA_AUDIO__DEFAULT_CODEC",
        &mut config.audio.default_codec,
    );
    apply_env_value(
        getter,
        "NEXORA_AUDIO__SAMPLE_RATE",
        &mut config.audio.sample_rate,
        "NEXORA_AUDIO__SAMPLE_RATE must be a valid integer",
    )?;
    apply_env_value(
        getter,
        "NEXORA_AUDIO__CHANNELS",
        &mut config.audio.channels,
        "NEXORA_AUDIO__CHANNELS must be a valid integer",
    )?;
    apply_env_value(
        getter,
        "NEXORA_CACHE__ENABLED",
        &mut config.cache.enabled,
        "NEXORA_CACHE__ENABLED must be true or false",
    )?;
    apply_env_value(
        getter,
        "NEXORA_CACHE__MAX_MEMORY_MB",
        &mut config.cache.max_memory_mb,
        "NEXORA_CACHE__MAX_MEMORY_MB must be a valid integer",
    )?;
    apply_env_value(
        getter,
        "NEXORA_CLUSTER__ENABLED",
        &mut config.cluster.enabled,
        "NEXORA_CLUSTER__ENABLED must be true or false",
    )?;
    apply_env_string(getter, "NEXORA_CLUSTER__ROLE", &mut config.cluster.role);
    apply_env_value(
        getter,
        "NEXORA_PLUGINS__ENABLED",
        &mut config.plugins.enabled,
        "NEXORA_PLUGINS__ENABLED must be true or false",
    )?;
    apply_env_value(
        getter,
        "NEXORA_PLUGINS__SANDBOX",
        &mut config.plugins.sandbox,
        "NEXORA_PLUGINS__SANDBOX must be true or false",
    )?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::fs;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::time::{SystemTime, UNIX_EPOCH};

    use nexora_error::ErrorCode;

    use super::NexoraConfig;

    static NEXT_FILE_ID: AtomicU64 = AtomicU64::new(0);

    fn unique_toml_path() -> PathBuf {
        let timestamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let file_id = NEXT_FILE_ID.fetch_add(1, Ordering::Relaxed);

        std::env::temp_dir().join(format!(
            "nexora-config-test-{}-{timestamp}-{file_id}.toml",
            std::process::id()
        ))
    }

    #[test]
    fn resolve_password_generates_a_credential_when_unset() {
        let dir = std::env::temp_dir().join(format!(
            "nexora-resolve-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&dir).unwrap();
        let password = super::resolve_password(None, |_: &str| None, || Some(dir.clone())).unwrap();
        assert!(password.is_some());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn default_server_binds_loopback() {
        assert_eq!(super::ServerConfig::default().host, "127.0.0.1");
    }

    #[test]
    fn the_machine_profile_reports_at_least_one_thread() {
        let profile = super::MachineProfile::detect();
        assert!(profile.cpu_threads >= 1);
        assert!(!profile.operating_system.is_empty());
    }

    #[test]
    fn the_detected_configuration_follows_the_machine() {
        let profile = super::MachineProfile {
            cpu_threads: 8,
            total_memory_mb: Some(8_192),
            operating_system: "test".to_owned(),
        };
        let config = super::NexoraConfig::detected_for(&profile);
        assert_eq!(config.engine.worker_threads, 8);
        assert_eq!(config.engine.max_sessions, 200);
        assert_eq!(config.cache.max_memory_mb, 2_048);
        // The values that do not depend on the machine stay at their defaults.
        assert_eq!(config.server.host, "127.0.0.1");
        assert_eq!(config.audio.default_codec, "opus");
    }

    #[test]
    fn the_detected_configuration_stays_inside_its_bounds() {
        let tiny = super::NexoraConfig::detected_for(&super::MachineProfile {
            cpu_threads: 1,
            total_memory_mb: Some(16),
            operating_system: "test".to_owned(),
        });
        assert_eq!(tiny.engine.worker_threads, 1);
        assert!(tiny.engine.max_sessions >= 1);
        assert!(tiny.cache.max_memory_mb >= 1);

        let huge = super::NexoraConfig::detected_for(&super::MachineProfile {
            cpu_threads: 512,
            total_memory_mb: Some(1_048_576),
            operating_system: "test".to_owned(),
        });
        assert_eq!(huge.engine.worker_threads, 512);
        assert!(huge.engine.max_sessions <= 2_000);
        assert!(huge.cache.max_memory_mb <= 4_096);
    }

    #[test]
    fn a_configuration_file_wins_over_the_detected_values() {
        let path = unique_toml_path();
        fs::write(&path, "[engine]\nworker_threads = 3\nmax_sessions = 7\n").unwrap();

        let config = super::NexoraConfig::load(Some(&path)).unwrap();
        assert_eq!(config.engine.worker_threads, 3);
        assert_eq!(config.engine.max_sessions, 7);
        let _ = fs::remove_file(&path);
    }

    #[test]
    fn a_configuration_file_keeps_the_detected_values_it_does_not_set() {
        let path = unique_toml_path();
        fs::write(&path, "[server]\nport = 9999\n").unwrap();

        let detected = super::NexoraConfig::detected();
        let config = super::NexoraConfig::load(Some(&path)).unwrap();
        assert_eq!(config.server.port, 9999);
        assert_eq!(config.engine.worker_threads, detected.engine.worker_threads);
        assert_eq!(config.engine.max_sessions, detected.engine.max_sessions);
        let _ = fs::remove_file(&path);
    }

    #[test]
    fn a_loopback_address_is_recognised() {
        for host in [
            "127.0.0.1",
            "127.0.0.53",
            "::1",
            "[::1]",
            "localhost",
            "LocalHost",
            " 127.0.0.1 ",
        ] {
            assert!(
                super::is_loopback_host(host),
                "{host} only reaches this machine"
            );
            assert!(
                super::ServerConfig {
                    host: host.to_owned(),
                    port: 8080,
                }
                .is_loopback()
            );
        }
    }

    #[test]
    fn a_remote_address_is_not_loopback() {
        for host in [
            "0.0.0.0",
            "::",
            "192.168.1.10",
            "10.0.0.1",
            "example.com",
            "nexora.local",
            "",
        ] {
            assert!(
                !super::is_loopback_host(host),
                "{host} can be reached from the network"
            );
        }
    }

    #[test]
    fn first_run_generates_a_private_credential() {
        let dir = std::env::temp_dir().join(format!(
            "nexora-first-run-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&dir).unwrap();
        let (password, path) = super::generate_first_run_credential(|| Some(dir.clone())).unwrap();
        assert!(password.len() >= 32);
        assert!(path.exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn weak_existing_credential_is_rejected() {
        let dir = std::env::temp_dir().join(format!(
            "nexora-weak-cred-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("credential"), "short").unwrap();
        let result = super::generate_first_run_credential(|| Some(dir.clone()));
        assert!(
            result.is_err(),
            "a weak stored credential must not be trusted"
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn generated_credential_file_is_owner_only_on_unix() {
        let dir = std::env::temp_dir().join(format!(
            "nexora-mode-cred-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&dir).unwrap();
        let (_password, path) = super::generate_first_run_credential(|| Some(dir.clone())).unwrap();
        assert!(path.exists(), "credential file must be created");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = fs::metadata(&path).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode, 0o600, "credential must be created owner-only");
        }
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn existing_credential_is_secured_when_read() {
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let dir = std::env::temp_dir().join(format!(
                "nexora-cred-perm-{}-{}",
                std::process::id(),
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_nanos()
            ));
            fs::create_dir_all(&dir).unwrap();
            let (password, path) =
                super::generate_first_run_credential(|| Some(dir.clone())).unwrap();
            fs::set_permissions(&path, fs::Permissions::from_mode(0o644)).unwrap();
            let (reused, _) = super::generate_first_run_credential(|| Some(dir.clone())).unwrap();
            assert_eq!(reused, password);
            let mode = fs::metadata(&path).unwrap().permissions().mode() & 0o777;
            assert_eq!(
                mode, 0o600,
                "an existing credential must be secured on read"
            );
            let _ = fs::remove_dir_all(&dir);
        }
    }

    #[test]
    fn default_configuration_is_valid() {
        let config = NexoraConfig::default();

        assert!(config.validate().is_ok());
        assert_eq!(config.server.port, 8080);
        assert_eq!(config.audio.default_codec, "opus");
    }

    #[test]
    fn toml_file_overrides_defaults() {
        let path = unique_toml_path();
        fs::write(
            &path,
            r#"
                [server]
                host = "127.0.0.1"
                port = 9090

                [engine]
                worker_threads = 6
                max_sessions = 200

                [audio]
                default_codec = "pcm_s16le"
                sample_rate = 44100
                channels = 1
            "#,
        )
        .expect("write temporary TOML file");

        let result = NexoraConfig::load_with_env_getter(Some(path.as_path()), &|_| None);
        let _ = fs::remove_file(&path);
        let config = result.expect("load TOML configuration");

        assert_eq!(config.server.host, "127.0.0.1");
        assert_eq!(config.server.port, 9090);
        assert_eq!(config.engine.worker_threads, 6);
        assert_eq!(config.engine.max_sessions, 200);
        assert_eq!(config.audio.default_codec, "pcm_s16le");
        assert_eq!(config.audio.sample_rate, 44_100);
        assert_eq!(config.audio.channels, 1);
        // The file says nothing about the cache, so the detected value stays.
        assert_eq!(
            config.cache.max_memory_mb,
            NexoraConfig::detected().cache.max_memory_mb
        );
    }

    #[test]
    fn environment_variables_override_toml_values() {
        let path = unique_toml_path();
        fs::write(
            &path,
            r#"
                [server]
                host = "10.0.0.1"
                port = 9000
            "#,
        )
        .expect("write temporary TOML file");

        let values = HashMap::from([
            ("NEXORA_SERVER__HOST", "192.0.2.2"),
            ("NEXORA_SERVER__PORT", "9200"),
        ]);
        let result = NexoraConfig::load_with_env_getter(Some(path.as_path()), &|name| {
            values.get(name).map(|value| (*value).to_string())
        });
        let _ = fs::remove_file(&path);
        let config = result.expect("load configuration with environment overrides");

        assert_eq!(config.server.host, "192.0.2.2");
        assert_eq!(config.server.port, 9200);
    }

    #[test]
    fn environment_variables_override_defaults() {
        let values = HashMap::from([
            ("NEXORA_SERVER__HOST", "192.0.2.1"),
            ("NEXORA_SERVER__PORT", "9100"),
            ("NEXORA_ENGINE__WORKER_THREADS", "3"),
            ("NEXORA_ENGINE__MAX_SESSIONS", "77"),
            ("NEXORA_AUDIO__DEFAULT_CODEC", "pcm_s16le"),
            ("NEXORA_AUDIO__SAMPLE_RATE", "44100"),
            ("NEXORA_AUDIO__CHANNELS", "1"),
            ("NEXORA_CACHE__ENABLED", "false"),
            ("NEXORA_CACHE__MAX_MEMORY_MB", "32"),
            ("NEXORA_CLUSTER__ENABLED", "true"),
            ("NEXORA_CLUSTER__ROLE", "worker"),
            ("NEXORA_PLUGINS__ENABLED", "false"),
            ("NEXORA_PLUGINS__SANDBOX", "false"),
        ]);

        let config = NexoraConfig::load_with_env_getter(None, &|name| {
            values.get(name).map(|value| (*value).to_string())
        })
        .expect("load environment configuration");

        assert_eq!(config.server.host, "192.0.2.1");
        assert_eq!(config.server.port, 9100);
        assert_eq!(config.engine.worker_threads, 3);
        assert_eq!(config.engine.max_sessions, 77);
        assert_eq!(config.audio.default_codec, "pcm_s16le");
        assert_eq!(config.audio.sample_rate, 44_100);
        assert_eq!(config.audio.channels, 1);
        assert!(!config.cache.enabled);
        assert_eq!(config.cache.max_memory_mb, 32);
        assert!(config.cluster.enabled);
        assert_eq!(config.cluster.role, "worker");
        assert!(!config.plugins.enabled);
        assert!(!config.plugins.sandbox);
    }

    #[test]
    fn invalid_environment_values_return_an_error_without_panicking() {
        let result = std::panic::catch_unwind(|| {
            NexoraConfig::load_with_env_getter(None, &|name| {
                if name == "NEXORA_SERVER__PORT" {
                    Some("not-a-port".to_owned())
                } else {
                    None
                }
            })
        });

        assert!(result.is_ok(), "configuration loading must not panic");
        let error = result
            .expect("load result should be available")
            .expect_err("invalid environment value should be rejected");
        assert_eq!(error.code(), ErrorCode::Config);
    }

    #[test]
    fn invalid_values_are_rejected() {
        let mut invalid_port = NexoraConfig::default();
        invalid_port.server.port = 0;

        let mut invalid_worker_threads = NexoraConfig::default();
        invalid_worker_threads.engine.worker_threads = 0;

        let mut invalid_max_sessions = NexoraConfig::default();
        invalid_max_sessions.engine.max_sessions = 0;

        let mut invalid_sample_rate = NexoraConfig::default();
        invalid_sample_rate.audio.sample_rate = 7_999;

        let mut invalid_channel_count = NexoraConfig::default();
        invalid_channel_count.audio.channels = 9;

        let mut invalid_cache_memory = NexoraConfig::default();
        invalid_cache_memory.cache.max_memory_mb = 0;

        let invalid_configs = [
            invalid_port,
            invalid_worker_threads,
            invalid_max_sessions,
            invalid_sample_rate,
            invalid_channel_count,
            invalid_cache_memory,
        ];

        for config in invalid_configs {
            let error = config.validate().expect_err("invalid configuration");
            assert_eq!(error.code(), ErrorCode::Config);
        }
    }

    #[test]
    fn invalid_file_values_return_an_error_without_panicking() {
        let path = unique_toml_path();
        fs::write(
            &path,
            r#"
                [server]
                port = 0
            "#,
        )
        .expect("write temporary TOML file");

        let no_environment = |_: &str| -> Option<String> { None };
        let result = std::panic::catch_unwind(|| {
            NexoraConfig::load_with_env_getter(Some(path.as_path()), &no_environment)
        });
        let _ = fs::remove_file(&path);

        assert!(result.is_ok(), "configuration loading must not panic");
        assert!(result.expect("load result should be available").is_err());
    }
}
