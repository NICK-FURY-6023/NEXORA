//! Centralized outbound HTTP transport for NEXORA.
//!
//! Every outbound request in the workspace goes through this crate so that a
//! single policy decides where a request may go, how large a response may be,
//! how long it may take, and where a downloaded body is stored.
//!
//! The guarantees are:
//!
//! * only `http` and `https` targets are accepted, and never with embedded
//!   credentials;
//! * every hostname is resolved through a resolver that refuses non-public
//!   answers, so a private-network target cannot be reached even when it is
//!   reached through a DNS name that resolves to it;
//! * redirects are re-validated against the same policy and are capped;
//! * responses are streamed and bounded by a byte limit and an idle timeout;
//! * a downloaded body is owned by an RAII handle, so a temporary file is
//!   removed when the owner is dropped, when the task is cancelled, and when
//!   the download fails.

mod policy;
mod resolver;

pub use policy::{HostPolicy, is_public_address};

use std::path::{Path, PathBuf};
use std::time::Duration;

use nexora_error::{NexoraError, NexoraResult};
use tokio::io::AsyncWriteExt;

use crate::resolver::PolicyResolver;

/// Time allowed for establishing a connection.
pub const DEFAULT_CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
/// Time allowed for a complete request, including the response body.
pub const DEFAULT_REQUEST_TIMEOUT: Duration = Duration::from_secs(300);
/// Time allowed between two body chunks before the transfer is abandoned.
pub const DEFAULT_IDLE_TIMEOUT: Duration = Duration::from_secs(30);
/// Largest response body the client accepts by default.
pub const DEFAULT_MAX_RESPONSE_BYTES: u64 = 512 * 1024 * 1024;
/// Largest number of redirects the client follows by default.
pub const DEFAULT_MAX_REDIRECTS: usize = 5;

const USER_AGENT: &str = concat!("nexora/", env!("CARGO_PKG_VERSION"));

/// Configuration for [`NexoraHttpClient`].
#[derive(Debug, Clone)]
pub struct HttpClientConfig {
    /// Time allowed for establishing a connection.
    pub connect_timeout: Duration,
    /// Time allowed for a complete request, including the response body.
    pub request_timeout: Duration,
    /// Time allowed between two body chunks before the transfer is abandoned.
    pub idle_timeout: Duration,
    /// Largest response body accepted, in bytes.
    pub max_response_bytes: u64,
    /// Largest number of redirects followed for one request.
    pub max_redirects: usize,
    /// Hosts the client may contact. Empty allows any host that passes the
    /// address policy.
    pub allowed_hosts: Vec<String>,
    /// Hosts that are explicitly allowed to resolve to a non-public address.
    /// Empty refuses every private-network target.
    pub private_hosts: Vec<String>,
    /// Directory used for downloaded temporary media. Empty uses the system
    /// temporary directory.
    pub temp_dir: Option<PathBuf>,
}

impl Default for HttpClientConfig {
    fn default() -> Self {
        Self {
            connect_timeout: DEFAULT_CONNECT_TIMEOUT,
            request_timeout: DEFAULT_REQUEST_TIMEOUT,
            idle_timeout: DEFAULT_IDLE_TIMEOUT,
            max_response_bytes: DEFAULT_MAX_RESPONSE_BYTES,
            max_redirects: DEFAULT_MAX_REDIRECTS,
            allowed_hosts: Vec::new(),
            private_hosts: Vec::new(),
            temp_dir: None,
        }
    }
}

impl HttpClientConfig {
    /// Adds a host the client may contact.
    pub fn with_allowed_host(mut self, host: impl Into<String>) -> Self {
        self.allowed_hosts.push(host.into());
        self
    }

    /// Allows a host to resolve to a non-public address.
    ///
    /// This is an explicit opt-in for local development and for deployments
    /// that fetch from a private media host; it is never enabled by default.
    pub fn with_private_host(mut self, host: impl Into<String>) -> Self {
        self.private_hosts.push(host.into());
        self
    }

    /// Sets the largest response body accepted, in bytes.
    pub fn with_max_response_bytes(mut self, bytes: u64) -> Self {
        self.max_response_bytes = bytes;
        self
    }

    /// Sets the largest number of redirects followed for one request.
    pub fn with_max_redirects(mut self, redirects: usize) -> Self {
        self.max_redirects = redirects;
        self
    }

    /// Sets the time allowed between two body chunks.
    pub fn with_idle_timeout(mut self, timeout: Duration) -> Self {
        self.idle_timeout = timeout;
        self
    }

    /// Sets the time allowed for establishing a connection.
    pub fn with_connect_timeout(mut self, timeout: Duration) -> Self {
        self.connect_timeout = timeout;
        self
    }

    /// Sets the time allowed for a complete request.
    pub fn with_request_timeout(mut self, timeout: Duration) -> Self {
        self.request_timeout = timeout;
        self
    }

    /// Sets the directory used for downloaded temporary media.
    pub fn with_temp_dir(mut self, directory: impl Into<PathBuf>) -> Self {
        self.temp_dir = Some(directory.into());
        self
    }
}

/// An HTTP client that enforces the workspace-wide egress policy.
#[derive(Debug, Clone)]
pub struct NexoraHttpClient {
    client: reqwest::Client,
    config: HttpClientConfig,
    policy: HostPolicy,
}

impl NexoraHttpClient {
    /// Builds a client for the given configuration.
    pub fn new(config: HttpClientConfig) -> NexoraResult<Self> {
        validate_config(&config)?;
        let policy = HostPolicy::new(config.allowed_hosts.clone(), config.private_hosts.clone());
        let client = reqwest::Client::builder()
            .connect_timeout(config.connect_timeout)
            .timeout(config.request_timeout)
            .user_agent(USER_AGENT)
            .redirect(redirect_policy(&policy, config.max_redirects))
            .dns_resolver(PolicyResolver::new(policy.clone()))
            .build()
            .map_err(|error| {
                NexoraError::config_with_source("cannot build the http client", error)
            })?;
        Ok(Self {
            client,
            config,
            policy,
        })
    }

    /// The configuration this client was built with.
    pub fn config(&self) -> &HttpClientConfig {
        &self.config
    }

    /// Validates a target without contacting it.
    pub fn validate_target(&self, url: &str) -> NexoraResult<()> {
        self.policy.validate(url)
    }

    /// Fetches a response body into memory, bounded by the configured limit.
    pub async fn get_bytes(&self, url: &str) -> NexoraResult<Vec<u8>> {
        let mut response = self.get_response(url).await?;
        let mut collected = Vec::new();
        while let Some(chunk) = self.next_chunk(&mut response).await? {
            if collected.len() as u64 + chunk.len() as u64 > self.config.max_response_bytes {
                return Err(NexoraError::invalid_input(
                    "the response is larger than the configured limit",
                ));
            }
            collected.extend_from_slice(&chunk);
        }
        Ok(collected)
    }

    /// Fetches a UTF-8 response body into memory.
    pub async fn get_text(&self, url: &str) -> NexoraResult<String> {
        let body = self.get_bytes(url).await?;
        String::from_utf8(body)
            .map_err(|_| NexoraError::service("the source returned a body that is not utf-8"))
    }

    /// Streams a response body into a temporary file.
    ///
    /// The returned handle owns the file: dropping it removes the file, so a
    /// failed download, a cancelled task and a finished playback all clean up
    /// after themselves.
    pub async fn download_to_temp(&self, url: &str) -> NexoraResult<DownloadedMedia> {
        let mut response = self.get_response(url).await?;
        let directory = self
            .config
            .temp_dir
            .clone()
            .unwrap_or_else(std::env::temp_dir);
        tokio::fs::create_dir_all(&directory)
            .await
            .map_err(|error| {
                NexoraError::io_with_source("cannot create the temporary directory", error)
            })?;
        let file = tempfile::Builder::new()
            .prefix("nexora-")
            .suffix(".media")
            .tempfile_in(&directory)
            .map_err(|error| {
                NexoraError::io_with_source("cannot create the temporary file", error)
            })?;
        let handle = file.as_file().try_clone().map_err(|error| {
            NexoraError::io_with_source("cannot open the temporary file", error)
        })?;
        let mut writer = tokio::fs::File::from_std(handle);
        let mut written = 0_u64;
        while let Some(chunk) = self.next_chunk(&mut response).await? {
            written = written.saturating_add(chunk.len() as u64);
            if written > self.config.max_response_bytes {
                return Err(NexoraError::invalid_input(
                    "the response is larger than the configured limit",
                ));
            }
            writer
                .write_all(&chunk)
                .await
                .map_err(|error| NexoraError::io_with_source("cannot store the source", error))?;
        }
        writer
            .flush()
            .await
            .map_err(|error| NexoraError::io_with_source("cannot store the source", error))?;
        drop(writer);
        Ok(DownloadedMedia {
            file,
            length: written,
        })
    }

    /// Sends the request and checks the response status and advertised size.
    async fn get_response(&self, url: &str) -> NexoraResult<reqwest::Response> {
        self.validate_target(url)?;
        let parsed = reqwest::Url::parse(url)
            .map_err(|_| NexoraError::invalid_input("the url cannot be parsed"))?;
        let response = self
            .client
            .get(parsed)
            .send()
            .await
            .map_err(|error| NexoraError::io_with_source("cannot reach the source", error))?;
        if !response.status().is_success() {
            return Err(NexoraError::service("the source refused the request"));
        }
        if let Some(length) = response.content_length()
            && length > self.config.max_response_bytes
        {
            return Err(NexoraError::invalid_input(
                "the response is larger than the configured limit",
            ));
        }
        Ok(response)
    }

    /// Reads the next body chunk, bounded by the idle timeout.
    async fn next_chunk(&self, response: &mut reqwest::Response) -> NexoraResult<Option<Vec<u8>>> {
        match tokio::time::timeout(self.config.idle_timeout, response.chunk()).await {
            Err(_) => Err(NexoraError::service(
                "the source stalled before the response completed",
            )),
            Ok(Err(error)) => Err(NexoraError::io_with_source("cannot read the source", error)),
            Ok(Ok(chunk)) => Ok(chunk.map(|value| value.to_vec())),
        }
    }
}

/// A downloaded body held in a temporary file.
///
/// The file is removed when this value is dropped.
#[derive(Debug)]
pub struct DownloadedMedia {
    file: tempfile::NamedTempFile,
    length: u64,
}

impl DownloadedMedia {
    /// The path of the temporary file.
    pub fn path(&self) -> &Path {
        self.file.path()
    }

    /// The number of bytes written to the file.
    pub fn length(&self) -> u64 {
        self.length
    }

    /// Keeps the file on disk and hands its path to the caller.
    ///
    /// The caller then owns the file and is responsible for removing it.
    pub fn into_persisted_path(self) -> NexoraResult<PathBuf> {
        self.file.into_temp_path().keep().map_err(|error| {
            NexoraError::io_with_source("cannot persist the downloaded media", error)
        })
    }
}

/// Rejects a configuration that cannot enforce a bound.
fn validate_config(config: &HttpClientConfig) -> NexoraResult<()> {
    if config.max_response_bytes == 0 {
        return Err(NexoraError::config(
            "the response size limit must be positive",
        ));
    }
    if config.max_redirects == 0 {
        return Err(NexoraError::config("the redirect limit must be positive"));
    }
    if config.connect_timeout.is_zero()
        || config.request_timeout.is_zero()
        || config.idle_timeout.is_zero()
    {
        return Err(NexoraError::config("the timeouts must be positive"));
    }
    Ok(())
}

/// Builds the redirect policy that re-applies the host policy.
fn redirect_policy(policy: &HostPolicy, max_redirects: usize) -> reqwest::redirect::Policy {
    let policy = policy.clone();
    reqwest::redirect::Policy::custom(move |attempt| {
        if attempt.previous().len() >= max_redirects {
            return attempt.stop();
        }
        match policy::validate_url(attempt.url(), &policy) {
            Ok(()) => attempt.follow(),
            Err(_) => attempt.error("the redirect target is not allowed"),
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_zero_byte_limit_is_refused() {
        let config = HttpClientConfig::default().with_max_response_bytes(0);
        assert!(NexoraHttpClient::new(config).is_err());
    }

    #[test]
    fn a_zero_redirect_limit_is_refused() {
        let config = HttpClientConfig {
            max_redirects: 0,
            ..HttpClientConfig::default()
        };
        assert!(NexoraHttpClient::new(config).is_err());
    }

    #[test]
    fn a_client_is_built_for_a_valid_configuration() {
        let client =
            NexoraHttpClient::new(HttpClientConfig::default()).expect("valid configuration");
        assert!(
            client
                .validate_target("https://example.com/audio.mp3")
                .is_ok()
        );
    }
}
