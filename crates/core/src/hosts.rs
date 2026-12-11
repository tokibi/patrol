//! The definition of GitHub hosts (github.com / GHES) and their persistence.

use std::collections::HashSet;
use std::sync::Arc;

use serde::{Deserialize, Serialize, Serializer};
use url::Url;

use crate::ids::HostId;
use crate::kv_store::KeyValueStore;

/// The API endpoints. In Swift they are in GitHubClient.swift, but they are derived from the host, so they are defined here
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GitHubEndpoint {
    pub graphql_url: Url,
    pub rest_base_url: Url,
}

impl GitHubEndpoint {
    pub fn dot_com() -> Self {
        Self {
            graphql_url: fixed_url("https://api.github.com/graphql"),
            rest_base_url: fixed_url("https://api.github.com"),
        }
    }
}

/// URLs from fixed string literals. A test verifies that parsing does not fail
fn fixed_url(literal: &str) -> Url {
    Url::parse(literal).unwrap_or_else(|_| unreachable!("固定のURLリテラルは常にパースできる"))
}

/// A named API host. A query refers to it to choose between GitHub.com and GHES.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", from = "GitHubHostWire")]
pub struct GitHubHost {
    pub id: HostId,
    /// The host name with no scheme or path (for example "github.com" / "ghes.example.com")
    pub hostname: String,
    /// The polling interval of this host (seconds)
    #[serde(serialize_with = "serialize_seconds")]
    pub poll_interval: f64,
}

/// For reading `GitHubHost`. Fills in missing or null keys of old data here
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct GitHubHostWire {
    id: HostId,
    hostname: String,
    poll_interval: Option<f64>,
}

impl From<GitHubHostWire> for GitHubHost {
    fn from(wire: GitHubHostWire) -> Self {
        Self {
            id: wire.id,
            hostname: wire.hostname,
            // Data saved before the per-host settings (Phase 12) has no key, so it is filled with the default value.
            // The retired old key (notifyOnNewNotification) is discarded without reading
            poll_interval: wire
                .poll_interval
                .unwrap_or(GitHubHost::DEFAULT_POLL_INTERVAL),
        }
    }
}

/// An integer number of seconds is written as an integer, the same as Swift's `JSONEncoder` (`60`) (serde_json's default is `60.0`)
fn serialize_seconds<S: Serializer>(seconds: &f64, serializer: S) -> Result<S::Ok, S::Error> {
    // Writes as an integer only an integer value below 2^53. This is the range f64 represents exactly
    if seconds.fract() == 0.0 && seconds.abs() < 9_007_199_254_740_992.0 {
        serializer.serialize_i64(*seconds as i64)
    } else {
        serializer.serialize_f64(*seconds)
    }
}

impl GitHubHost {
    pub const DEFAULT_POLL_INTERVAL: f64 = 60.0;

    /// The id is fixed so that the target of `QueryConfig.hostID == nil` is always the same.
    pub const DOT_COM_ID: HostId = HostId::from_u128(0x9DA9DE28_0001_4000_8000_000000000001);
    pub const DOT_COM_HOSTNAME: &'static str = "github.com";

    pub fn new(id: HostId, hostname: impl Into<String>) -> Self {
        Self {
            id,
            hostname: hostname.into(),
            poll_interval: Self::DEFAULT_POLL_INTERVAL,
        }
    }

    pub fn dot_com() -> Self {
        Self::new(Self::DOT_COM_ID, Self::DOT_COM_HOSTNAME)
    }

    /// Allows only host names that can be embedded safely in a URL (lowercase letters and digits, dots, hyphens, and an optional :port).
    /// If userinfo (@) or path separators slip in, a request could go to an unintended host
    /// depending on how the URL parser reads it, so the model layer rejects them too, not only the UI layer
    pub fn is_valid_hostname(hostname: &str) -> bool {
        Self::split_host_and_port(hostname).is_some()
    }

    /// Splits a validated host name into the host part and the port
    fn split_host_and_port(hostname: &str) -> Option<(&str, Option<u16>)> {
        let mut parts = hostname.split(':');
        let host = parts.next()?;
        let port = parts.next();
        if parts.next().is_some() {
            return None;
        }
        let allowed =
            |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '.' || c == '-';
        let edge = |c: char| c == '-' || c == '.';
        if host.is_empty()
            || !host.chars().all(allowed)
            || host.starts_with(edge)
            || host.ends_with(edge)
        {
            return None;
        }
        let port = match port {
            Some(text) => {
                // A leading "+" is accepted, the same as Swift's `Int(_:)`
                let number: i64 = text.parse().ok()?;
                Some(u16::try_from(number).ok().filter(|port| *port != 0)?)
            }
            None => None,
        };
        Some((host, port))
    }

    /// The endpoint URLs are derived from the host name by convention (individual input is not allowed).
    /// An invalid host name is replaced with a reserved domain that always fails (RFC 2606)
    /// (normally it has already been rejected by validation before saving)
    pub fn endpoint(&self) -> GitHubEndpoint {
        if self.hostname == Self::DOT_COM_HOSTNAME {
            return GitHubEndpoint::dot_com();
        }
        let urls = Self::split_host_and_port(&self.hostname).and_then(|(host, port)| {
            let authority = match port {
                Some(port) => format!("{host}:{port}"),
                None => host.to_owned(),
            };
            Some((
                Url::parse(&format!("https://{authority}/api/graphql")).ok()?,
                Url::parse(&format!("https://{authority}/api/v3")).ok()?,
            ))
        });
        match urls {
            Some((graphql_url, rest_base_url)) => GitHubEndpoint {
                graphql_url,
                rest_base_url,
            },
            None => GitHubEndpoint {
                graphql_url: fixed_url("https://invalid.invalid/api/graphql"),
                rest_base_url: fixed_url("https://invalid.invalid/api/v3"),
            },
        }
    }
}

/// Persistence of the host list.
pub struct HostStore {
    store: Arc<dyn KeyValueStore>,
}

impl HostStore {
    const KEY: &'static str = "hosts.v1";

    pub fn new(store: Arc<dyn KeyValueStore>) -> Self {
        Self { store }
    }

    /// Always includes dotCom first (only [dotCom] if nothing is saved).
    /// As a defense against broken or old data, and to prevent double polling and duplicate notifications for the same host,
    /// invalid host names and duplicate host names (including duplicates of dotCom) are dropped when loading.
    /// From a saved dotCom entry, only the per-host settings are carried over, and the id and hostname are fixed
    pub fn load(&self) -> Vec<GitHubHost> {
        let Some(hosts) = self
            .store
            .get(Self::KEY)
            .and_then(|json| serde_json::from_str::<Vec<GitHubHost>>(&json).ok())
        else {
            return vec![GitHubHost::dot_com()];
        };
        let mut dot_com = GitHubHost::dot_com();
        if let Some(saved) = hosts.iter().find(|host| host.id == GitHubHost::DOT_COM_ID) {
            dot_com.poll_interval = saved.poll_interval;
        }
        let mut seen_hostnames: HashSet<&str> = HashSet::from([GitHubHost::DOT_COM_HOSTNAME]);
        let extras: Vec<GitHubHost> = hosts
            .iter()
            .filter(|host| {
                host.id != GitHubHost::DOT_COM_ID
                    && GitHubHost::is_valid_hostname(&host.hostname)
                    && seen_hostnames.insert(&host.hostname)
            })
            .cloned()
            .collect();
        let mut loaded = vec![dot_com];
        loaded.extend(extras);
        loaded
    }

    pub fn save(&self, hosts: &[GitHubHost]) {
        if let Ok(json) = serde_json::to_string(hosts) {
            self.store.set(Self::KEY, &json);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kv_store::MemoryStore;
    use crate::test_data;

    fn host(hostname: &str) -> GitHubHost {
        GitHubHost::new(test_data::unique_host_id(), hostname)
    }

    #[test]
    fn dot_com_endpoint_matches_existing_constant() {
        assert_eq!(GitHubHost::dot_com().hostname, "github.com");
        assert_eq!(
            GitHubHost::dot_com().endpoint().graphql_url,
            GitHubEndpoint::dot_com().graphql_url
        );
        assert_eq!(
            GitHubHost::dot_com().endpoint().rest_base_url,
            GitHubEndpoint::dot_com().rest_base_url
        );
    }

    #[test]
    fn ghes_endpoint_is_derived_from_hostname() {
        let endpoint = host("ghes.example.com").endpoint();

        assert_eq!(
            endpoint.graphql_url.as_str(),
            "https://ghes.example.com/api/graphql"
        );
        assert_eq!(
            endpoint.rest_base_url.as_str(),
            "https://ghes.example.com/api/v3"
        );
    }

    #[test]
    fn hostname_git_hub_com_always_uses_dot_com_endpoint() {
        // Even with an id different from dotCom, if the hostname is github.com the endpoint is api.github.com
        let endpoint = host("github.com").endpoint();

        assert_eq!(endpoint.graphql_url, GitHubEndpoint::dot_com().graphql_url);
        assert_eq!(
            endpoint.rest_base_url,
            GitHubEndpoint::dot_com().rest_base_url
        );
    }

    #[test]
    fn dot_com_id_is_stable() {
        assert_eq!(GitHubHost::dot_com().id, GitHubHost::dot_com().id);
        assert_eq!(GitHubHost::dot_com(), GitHubHost::dot_com());
        assert_eq!(
            GitHubHost::dot_com().id.to_string(),
            "9DA9DE28-0001-4000-8000-000000000001"
        );
    }

    #[test]
    fn is_valid_hostname_accepts_typical_hostnames() {
        assert!(GitHubHost::is_valid_hostname("github.com"));
        assert!(GitHubHost::is_valid_hostname("ghes.example.com"));
        assert!(GitHubHost::is_valid_hostname("ghes.example.com:8443"));
        assert!(GitHubHost::is_valid_hostname("10.0.0.1"));
    }

    #[test]
    fn is_valid_hostname_rejects_unsafe_strings() {
        assert!(!GitHubHost::is_valid_hostname(""));
        assert!(!GitHubHost::is_valid_hostname("bad host"));
        // userinfo slipping in
        assert!(!GitHubHost::is_valid_hostname("ghes.example.com@evil.com"));
        assert!(!GitHubHost::is_valid_hostname("ghes.example.com/path"));
        assert!(!GitHubHost::is_valid_hostname("ghes.example.com?x"));
        assert!(!GitHubHost::is_valid_hostname("-lead.example.com"));
        assert!(!GitHubHost::is_valid_hostname("trail.example.com-"));
        // Lowercasing is the UI side's job
        assert!(!GitHubHost::is_valid_hostname("Upper.Example.com"));
        assert!(!GitHubHost::is_valid_hostname("ghes.example.com:"));
        assert!(!GitHubHost::is_valid_hostname("ghes.example.com:abc"));
        assert!(!GitHubHost::is_valid_hostname("ghes.example.com:0"));
        assert!(!GitHubHost::is_valid_hostname("ghes.example.com:1:2"));
    }

    #[test]
    fn endpoint_with_invalid_hostname_falls_back_without_crashing() {
        // Even with stored data that slipped past validation, it does not crash, and falls back to a host that always fails
        let endpoint = host("ghes.example.com@evil.com").endpoint();

        assert_eq!(endpoint.graphql_url.host_str(), Some("invalid.invalid"));
        assert_eq!(endpoint.rest_base_url.host_str(), Some("invalid.invalid"));
    }

    #[test]
    fn endpoint_supports_port() {
        let endpoint = host("ghes.example.com:8443").endpoint();

        assert_eq!(
            endpoint.graphql_url.as_str(),
            "https://ghes.example.com:8443/api/graphql"
        );
        assert_eq!(
            endpoint.rest_base_url.as_str(),
            "https://ghes.example.com:8443/api/v3"
        );
    }

    #[test]
    fn poll_interval_is_written_like_the_swift_encoder() {
        let json = |poll_interval: f64| {
            let host = GitHubHost {
                poll_interval,
                ..GitHubHost::dot_com()
            };
            serde_json::to_string(&host).unwrap()
        };

        // An integer number of seconds is written as an integer, and a fraction as a fraction
        assert!(json(60.0).ends_with(r#""pollInterval":60}"#));
        assert!(json(0.0).ends_with(r#""pollInterval":0}"#));
        assert!(json(-30.0).ends_with(r#""pollInterval":-30}"#));
        assert!(json(90.5).ends_with(r#""pollInterval":90.5}"#));
        // Up to 2^53 - 1 it is an integer. Beyond that it is written as floating point (converting to i64 could change the meaning)
        assert!(json(9_007_199_254_740_991.0).ends_with(r#""pollInterval":9007199254740991}"#));
        assert!(json(9_007_199_254_740_992.0).ends_with(r#""pollInterval":9007199254740992.0}"#));
        let huge: GitHubHost = serde_json::from_str(&json(1e300)).unwrap();
        assert_eq!(huge.poll_interval, 1e300);
        // Reading accepts both integers and fractions
        let decoded: GitHubHost = serde_json::from_str(&json(90.5)).unwrap();
        assert_eq!(decoded.poll_interval, 90.5);
    }

    #[test]
    fn decode_legacy_data_without_per_host_settings_uses_defaults() {
        // Data saved before pollInterval (Phase 12).
        // Can be read even if the retired old key (notifyOnNewNotification) remains, ignoring it
        let json = r#"
        {"id":"11111111-0000-4000-8000-000000000001","hostname":"ghes.example.com",
         "notifyOnNewNotification":false}
        "#;

        let host: GitHubHost = serde_json::from_str(json).unwrap();

        assert_eq!(host.poll_interval, 60.0);
    }

    fn new_store() -> (Arc<MemoryStore>, HostStore) {
        let memory = Arc::new(MemoryStore::new());
        let store = HostStore::new(memory.clone());
        (memory, store)
    }

    #[test]
    fn load_returns_dot_com_when_nothing_saved() {
        let (_, store) = new_store();

        assert_eq!(store.load(), vec![GitHubHost::dot_com()]);
    }

    #[test]
    fn save_then_load_round_trips() {
        let (_, store) = new_store();
        let ghes = host("ghes.example.com");

        store.save(&[GitHubHost::dot_com(), ghes.clone()]);

        assert_eq!(store.load(), vec![GitHubHost::dot_com(), ghes]);
    }

    #[test]
    fn load_prepends_dot_com_when_missing() {
        let (_, store) = new_store();
        let ghes = host("ghes.example.com");

        store.save(std::slice::from_ref(&ghes));

        assert_eq!(store.load(), vec![GitHubHost::dot_com(), ghes]);
    }

    #[test]
    fn load_keeps_dot_com_first() {
        let (_, store) = new_store();
        let ghes = host("ghes.example.com");

        store.save(&[ghes.clone(), GitHubHost::dot_com()]);

        assert_eq!(store.load(), vec![GitHubHost::dot_com(), ghes]);
    }

    #[test]
    fn load_returns_dot_com_on_corrupt_data() {
        let (memory, store) = new_store();
        memory.set("hosts.v1", "garbage");

        assert_eq!(store.load(), vec![GitHubHost::dot_com()]);
    }

    #[test]
    fn load_drops_invalid_hostnames() {
        let (_, store) = new_store();
        let ghes = host("ghes.example.com");
        let invalid = host("ghes.example.com@evil.com");

        store.save(&[ghes.clone(), invalid]);

        assert_eq!(store.load(), vec![GitHubHost::dot_com(), ghes]);
    }

    #[test]
    fn load_drops_duplicate_hostnames() {
        let (_, store) = new_store();
        let ghes = host("ghes.example.com");
        let ghes_again = host("ghes.example.com");
        let dot_com_again = host("github.com");

        store.save(&[ghes.clone(), ghes_again, dot_com_again]);

        // Registering the same host name twice keeps the first (prevents double polling and duplicate notifications)
        assert_eq!(store.load(), vec![GitHubHost::dot_com(), ghes]);
    }

    #[test]
    fn load_preserves_dot_com_settings() {
        let (_, store) = new_store();
        let dot_com = GitHubHost {
            poll_interval: 300.0,
            ..GitHubHost::dot_com()
        };
        let ghes = GitHubHost {
            poll_interval: 30.0,
            ..host("ghes.example.com")
        };

        store.save(&[dot_com, ghes]);
        let loaded = store.load();

        assert_eq!(
            loaded.first().map(|host| host.id),
            Some(GitHubHost::DOT_COM_ID)
        );
        assert_eq!(loaded.first().map(|host| host.poll_interval), Some(300.0));
        assert_eq!(loaded.get(1).map(|host| host.poll_interval), Some(30.0));
    }

    #[test]
    fn load_forces_dot_com_identity_while_keeping_settings() {
        // Even if the hostname of the dotCom id entry was rewritten, only the settings carry over, and the id and hostname are fixed
        let (_, store) = new_store();
        let tampered = GitHubHost {
            hostname: "evil.example.com".to_owned(),
            poll_interval: 30.0,
            ..GitHubHost::dot_com()
        };

        store.save(&[tampered]);
        let loaded = store.load();

        assert_eq!(loaded.len(), 1);
        assert_eq!(loaded[0].hostname, "github.com");
        assert_eq!(loaded[0].id, GitHubHost::DOT_COM_ID);
        assert_eq!(loaded[0].poll_interval, 30.0);
    }
}
