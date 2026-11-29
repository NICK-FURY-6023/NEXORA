//! Outbound request policy: URL shape, host allow-lists and address classes.
//!
//! The policy is deliberately independent of the HTTP client so that every
//! caller can validate a target before a request is built, and so that the
//! DNS resolver and the redirect handler apply exactly the same rules.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

use nexora_error::{NexoraError, NexoraResult};

/// Host rules applied to every outbound request.
///
/// Two independent lists are kept:
///
/// * `allowed_hosts` restricts which hosts may be contacted at all. An empty
///   list means "any host that passes the address policy".
/// * `private_hosts` names the hosts that are explicitly allowed to resolve
///   to a non-public address. The list is empty by default, so a loopback,
///   link-local or private-network target is refused unless an operator opts
///   in by name.
#[derive(Debug, Clone, Default)]
pub struct HostPolicy {
    allowed_hosts: Vec<String>,
    private_hosts: Vec<String>,
}

impl HostPolicy {
    /// Builds a policy from raw host lists.
    ///
    /// Entries are matched case-insensitively. A leading dot makes an entry
    /// match the domain itself and every subdomain of it.
    pub fn new(allowed_hosts: Vec<String>, private_hosts: Vec<String>) -> Self {
        Self {
            allowed_hosts: normalize_hosts(&allowed_hosts),
            private_hosts: normalize_hosts(&private_hosts),
        }
    }

    /// True when the host may be contacted at all.
    pub fn allows_host(&self, host: &str) -> bool {
        self.allowed_hosts.is_empty() || matches_any(&self.allowed_hosts, host)
    }

    /// True when the host is explicitly allowed to resolve to a private address.
    pub fn allows_private(&self, host: &str) -> bool {
        matches_any(&self.private_hosts, host)
    }

    /// Validates a URL string against this policy.
    pub fn validate(&self, url: &str) -> NexoraResult<()> {
        let parsed = reqwest::Url::parse(url)
            .map_err(|_| NexoraError::invalid_input("the url cannot be parsed"))?;
        validate_url(&parsed, self).map_err(NexoraError::invalid_input)
    }
}

/// Validates an already parsed URL against a host policy.
pub(crate) fn validate_url(url: &reqwest::Url, policy: &HostPolicy) -> Result<(), &'static str> {
    match url.scheme() {
        "http" | "https" => {}
        _ => return Err("only http and https urls are allowed"),
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err("urls with embedded credentials are not allowed");
    }
    let host = host_of(url).ok_or("the url has no host")?;
    if host.is_empty() {
        return Err("the url has no host");
    }
    if host == "localhost" || host.ends_with(".localhost") {
        return Err("localhost is not an allowed target");
    }
    if !policy.allows_host(&host) {
        return Err("the host is not allowed");
    }
    if let Some(address) = ip_literal(&host)
        && !is_public_address(&address)
        && !policy.allows_private(&host)
    {
        return Err("private network targets are not allowed");
    }
    Ok(())
}

/// Returns the lowercase host of a URL without IPv6 brackets.
pub(crate) fn host_of(url: &reqwest::Url) -> Option<String> {
    let raw = url.host_str()?;
    let host = raw
        .trim_start_matches('[')
        .trim_end_matches(']')
        .trim_end_matches('.');
    Some(host.to_ascii_lowercase())
}

/// Parses a host as an IP address literal when it is one.
fn ip_literal(host: &str) -> Option<IpAddr> {
    host.parse::<IpAddr>().ok()
}

/// Normalizes host entries for comparison.
fn normalize_hosts(hosts: &[String]) -> Vec<String> {
    hosts
        .iter()
        .map(|host| {
            let trimmed = host.trim();
            let without_brackets = trimmed.trim_start_matches('[').trim_end_matches(']');
            let lowered = without_brackets.trim_end_matches('.').to_ascii_lowercase();
            if let Some(suffix) = lowered.strip_prefix('.') {
                format!(".{suffix}")
            } else {
                lowered
            }
        })
        .filter(|host| !host.is_empty() && host != ".")
        .collect()
}

/// Matches a host against a normalized entry list.
fn matches_any(entries: &[String], host: &str) -> bool {
    let host = host.trim_end_matches('.').to_ascii_lowercase();
    entries.iter().any(|entry| {
        if let Some(suffix) = entry.strip_prefix('.') {
            host == suffix || host.ends_with(entry.as_str())
        } else {
            host == entry.as_str()
        }
    })
}

/// True when the address is globally routable.
///
/// Loopback, private, carrier-grade NAT, link-local, multicast, documentation,
/// benchmarking, discard-only and protocol-assignment ranges are refused, so a
/// request can never reach a service that is only reachable from the host or
/// from the deployment network.
pub fn is_public_address(address: &IpAddr) -> bool {
    match address {
        IpAddr::V4(value) => is_public_v4(value),
        IpAddr::V6(value) => is_public_v6(value),
    }
}

/// True when the IPv4 address is globally routable.
fn is_public_v4(address: &Ipv4Addr) -> bool {
    let octets = address.octets();
    // 0.0.0.0/8 "this network" and 127.0.0.0/8 loopback.
    if octets[0] == 0 || octets[0] == 127 {
        return false;
    }
    // 10.0.0.0/8 private.
    if octets[0] == 10 {
        return false;
    }
    // 100.64.0.0/10 carrier-grade NAT.
    if octets[0] == 100 && (64..128).contains(&octets[1]) {
        return false;
    }
    // 169.254.0.0/16 link-local, including the cloud metadata endpoint.
    if octets[0] == 169 && octets[1] == 254 {
        return false;
    }
    // 172.16.0.0/12 private.
    if octets[0] == 172 && (16..32).contains(&octets[1]) {
        return false;
    }
    // 192.0.0.0/24 protocol assignments and 192.0.2.0/24 documentation.
    if octets[0] == 192 && octets[1] == 0 && (octets[2] == 0 || octets[2] == 2) {
        return false;
    }
    // 192.88.99.0/24 deprecated 6to4 relay anycast.
    if octets[0] == 192 && octets[1] == 88 && octets[2] == 99 {
        return false;
    }
    // 192.168.0.0/16 private.
    if octets[0] == 192 && octets[1] == 168 {
        return false;
    }
    // 198.18.0.0/15 benchmarking.
    if octets[0] == 198 && (18..20).contains(&octets[1]) {
        return false;
    }
    // 198.51.100.0/24 documentation.
    if octets[0] == 198 && octets[1] == 51 && octets[2] == 100 {
        return false;
    }
    // 203.0.113.0/24 documentation.
    if octets[0] == 203 && octets[1] == 0 && octets[2] == 113 {
        return false;
    }
    // 224.0.0.0/4 multicast and 240.0.0.0/4 reserved, including broadcast.
    if octets[0] >= 224 {
        return false;
    }
    true
}

/// True when the IPv6 address is globally routable.
fn is_public_v6(address: &Ipv6Addr) -> bool {
    if address.is_loopback() || address.is_unspecified() || address.is_multicast() {
        return false;
    }
    let segments = address.segments();
    // fc00::/7 unique local.
    if segments[0] & 0xfe00 == 0xfc00 {
        return false;
    }
    // fe80::/10 link-local and fec0::/10 deprecated site-local.
    if segments[0] & 0xffc0 == 0xfe80 || segments[0] & 0xffc0 == 0xfec0 {
        return false;
    }
    // ::ffff:0:0/96 IPv4-mapped and ::0:0/96 IPv4-compatible addresses are
    // judged by the address they carry.
    if let Some(embedded) = address.to_ipv4() {
        return is_public_v4(&embedded);
    }
    // 64:ff9b::/96 NAT64 and 64:ff9b:1::/48 local-use NAT64.
    if let Some(embedded) = nat64_embedded(address) {
        return is_public_v4(&embedded);
    }
    // 100::/64 discard-only.
    if segments[0] == 0x0100 && segments[1] == 0 && segments[2] == 0 && segments[3] == 0 {
        return false;
    }
    // 2001:db8::/32 documentation.
    if segments[0] == 0x2001 && segments[1] == 0x0db8 {
        return false;
    }
    // 2001:2::/48 benchmarking.
    if segments[0] == 0x2001 && segments[1] == 0x0002 && segments[2] == 0 {
        return false;
    }
    // 2001:10::/28 ORCHID.
    if segments[0] == 0x2001 && segments[1] & 0xfff0 == 0x0010 {
        return false;
    }
    // 2002::/16 6to4 carries an IPv4 address in its next 32 bits.
    if segments[0] == 0x2002 {
        let embedded = Ipv4Addr::new(
            (segments[1] >> 8) as u8,
            segments[1] as u8,
            (segments[2] >> 8) as u8,
            segments[2] as u8,
        );
        return is_public_v4(&embedded);
    }
    true
}

/// Extracts the IPv4 address carried by a NAT64 prefix.
fn nat64_embedded(address: &Ipv6Addr) -> Option<Ipv4Addr> {
    let segments = address.segments();
    let well_known = segments[0] == 0x0064
        && segments[1] == 0xff9b
        && segments[2] == 0
        && segments[3] == 0
        && segments[4] == 0;
    let local_use = segments[0] == 0x0064 && segments[1] == 0xff9b && segments[2] == 0x0001;
    if !well_known && !local_use {
        return None;
    }
    let octets = address.octets();
    Some(Ipv4Addr::new(
        octets[12], octets[13], octets[14], octets[15],
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn public_ipv4_addresses_are_allowed() {
        for address in ["8.8.8.8", "1.1.1.1", "203.0.114.1", "93.184.216.34"] {
            assert!(
                is_public_address(&address.parse().expect("valid address")),
                "{address}"
            );
        }
    }

    #[test]
    fn private_ipv4_addresses_are_refused() {
        for address in [
            "0.0.0.0",
            "10.0.0.1",
            "100.64.0.1",
            "127.0.0.1",
            "169.254.169.254",
            "172.16.0.1",
            "172.31.255.255",
            "192.0.0.1",
            "192.0.2.1",
            "192.88.99.1",
            "192.168.1.1",
            "198.18.0.1",
            "198.51.100.1",
            "203.0.113.1",
            "224.0.0.1",
            "255.255.255.255",
        ] {
            assert!(
                !is_public_address(&address.parse().expect("valid address")),
                "{address}"
            );
        }
    }

    #[test]
    fn private_ipv6_addresses_are_refused() {
        for address in [
            "::",
            "::1",
            "fc00::1",
            "fd12:3456::1",
            "fe80::1",
            "fec0::1",
            "ff02::1",
            "2001:db8::1",
            "2001:2::1",
            "2001:10::1",
            "100::1",
            "::ffff:127.0.0.1",
            "::ffff:10.0.0.1",
            "64:ff9b::127.0.0.1",
            "2002:7f00:0001::1",
        ] {
            assert!(
                !is_public_address(&address.parse().expect("valid address")),
                "{address}"
            );
        }
    }

    #[test]
    fn public_ipv6_addresses_are_allowed() {
        for address in [
            "2606:4700:4700::1111",
            "2001:4860:4860::8888",
            "2a00:1450:4001::1",
        ] {
            assert!(
                is_public_address(&address.parse().expect("valid address")),
                "{address}"
            );
        }
    }

    #[test]
    fn host_entries_match_subdomains() {
        let policy = HostPolicy::new(vec![".example.com".to_owned()], Vec::new());
        assert!(policy.allows_host("example.com"));
        assert!(policy.allows_host("cdn.example.com"));
        assert!(!policy.allows_host("notexample.com"));
        assert!(!policy.allows_host("example.org"));
    }

    #[test]
    fn private_host_entries_are_exact() {
        let policy = HostPolicy::new(Vec::new(), vec!["127.0.0.1".to_owned()]);
        assert!(policy.allows_private("127.0.0.1"));
        assert!(!policy.allows_private("127.0.0.2"));
    }
}
