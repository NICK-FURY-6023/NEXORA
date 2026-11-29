//! DNS resolution that refuses non-public answers.
//!
//! The resolver is installed on the HTTP client, so every connection the
//! client opens goes through it. A hostname that resolves to a loopback,
//! private or otherwise reserved address is refused before a socket is
//! opened, which closes the DNS-rebinding hole that a URL-only check leaves
//! open.

use std::error::Error;
use std::fmt;
use std::net::SocketAddr;

use crate::policy::{HostPolicy, is_public_address};

type BoxError = Box<dyn Error + Send + Sync>;

/// Resolver that only hands public addresses to the HTTP client.
pub(crate) struct PolicyResolver {
    policy: HostPolicy,
}

impl PolicyResolver {
    /// Builds a resolver for the given host policy.
    pub(crate) fn new(policy: HostPolicy) -> Self {
        Self { policy }
    }
}

impl reqwest::dns::Resolve for PolicyResolver {
    fn resolve(&self, name: reqwest::dns::Name) -> reqwest::dns::Resolving {
        let host = name.as_str().trim_end_matches('.').to_ascii_lowercase();
        let policy = self.policy.clone();
        Box::pin(async move {
            let lookup = tokio::net::lookup_host((host.as_str(), 0))
                .await
                .map_err(|error| Box::new(error) as BoxError)?;
            let addresses = filter_addresses(&host, lookup.collect(), &policy)?;
            Ok(Box::new(addresses.into_iter()) as reqwest::dns::Addrs)
        })
    }
}

/// Keeps only the addresses the policy permits for a host.
fn filter_addresses(
    host: &str,
    addresses: Vec<SocketAddr>,
    policy: &HostPolicy,
) -> Result<Vec<SocketAddr>, BoxError> {
    if addresses.is_empty() {
        return Err(Box::new(PolicyError("the host did not resolve")));
    }
    if policy.allows_private(host) {
        return Ok(addresses);
    }
    for address in &addresses {
        if !is_public_address(&address.ip()) {
            return Err(Box::new(PolicyError(
                "the host resolves to a non-public address",
            )));
        }
    }
    Ok(addresses)
}

/// Failure raised when a name cannot be used for an outbound request.
#[derive(Debug)]
struct PolicyError(&'static str);

impl fmt::Display for PolicyError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.0)
    }
}

impl Error for PolicyError {}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::{IpAddr, Ipv4Addr};

    fn address() -> SocketAddr {
        SocketAddr::new(IpAddr::V4(Ipv4Addr::new(127, 0, 0, 1)), 8080)
    }

    #[test]
    fn a_private_answer_is_refused() {
        let policy = HostPolicy::default();
        let error = filter_addresses("media.example", vec![address()], &policy);
        assert!(error.is_err());
    }

    #[test]
    fn a_public_answer_is_kept() {
        let policy = HostPolicy::default();
        let public = SocketAddr::new(IpAddr::V4(Ipv4Addr::new(93, 184, 216, 34)), 443);
        let kept = filter_addresses("media.example", vec![public], &policy).expect("public answer");
        assert_eq!(kept.len(), 1);
    }

    #[test]
    fn an_explicitly_allowed_private_host_is_kept() {
        let policy = HostPolicy::new(Vec::new(), vec!["127.0.0.1".to_owned()]);
        let kept =
            filter_addresses("127.0.0.1", vec![address()], &policy).expect("allowlisted host");
        assert_eq!(kept.len(), 1);
    }

    #[test]
    fn an_empty_answer_is_refused() {
        let policy = HostPolicy::default();
        assert!(filter_addresses("media.example", Vec::new(), &policy).is_err());
    }

    #[test]
    fn a_mixed_answer_set_is_refused() {
        let policy = HostPolicy::default();
        let public = SocketAddr::new(IpAddr::V4(Ipv4Addr::new(93, 184, 216, 34)), 443);
        let error = filter_addresses("media.example", vec![public, address()], &policy);
        assert!(
            error.is_err(),
            "one non-public answer is enough to refuse the name"
        );
    }

    #[test]
    fn a_hostname_resolving_to_a_private_address_is_refused() {
        let policy = HostPolicy::default();
        let private = SocketAddr::new(IpAddr::V4(Ipv4Addr::new(10, 0, 0, 7)), 8080);
        let error = filter_addresses("internal.example", vec![private], &policy)
            .expect_err("the private answer must be refused");
        assert!(error.to_string().contains("non-public address"));
    }
}
