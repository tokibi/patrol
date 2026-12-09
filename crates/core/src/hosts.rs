//! GitHubのホスト(github.com / GHES)の定義とその永続化。

use std::collections::HashSet;
use std::sync::Arc;

use serde::{Deserialize, Serialize, Serializer};
use url::Url;

use crate::ids::HostId;
use crate::kv_store::KeyValueStore;

/// APIのエンドポイント。SwiftではGitHubClient.swiftにあるが、ホストから導出するためここで定義する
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

/// 固定の文字列リテラルのURL。パースに失敗しないことはテストで確認している
fn fixed_url(literal: &str) -> Url {
    Url::parse(literal).unwrap_or_else(|_| unreachable!("固定のURLリテラルは常にパースできる"))
}

/// 名前付きAPIホスト。クエリはこれを参照してGitHub.com/GHESを使い分ける。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", from = "GitHubHostWire")]
pub struct GitHubHost {
    pub id: HostId,
    /// スキーム・パスなしのホスト名(例: "github.com" / "ghes.example.com")
    pub hostname: String,
    /// このホストのポーリング間隔(秒)
    #[serde(serialize_with = "serialize_seconds")]
    pub poll_interval: f64,
}

/// `GitHubHost` の読み込み用。旧データのキー欠落・nullの補完をここで行う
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
            // ホスト別設定(Phase 12)導入以前の保存データにはキーがないため、デフォルト値で補完する。
            // 撤廃済みの旧キー(notifyOnNewNotification)は読み込まずに破棄する
            poll_interval: wire
                .poll_interval
                .unwrap_or(GitHubHost::DEFAULT_POLL_INTERVAL),
        }
    }
}

/// 整数の秒数は、Swiftの `JSONEncoder`(`60`)と同じく整数として書く(serde_jsonの既定は `60.0`)
fn serialize_seconds<S: Serializer>(seconds: &f64, serializer: S) -> Result<S::Ok, S::Error> {
    // 2^53未満の整数値だけを整数として書く。f64として正確に表せる範囲
    if seconds.fract() == 0.0 && seconds.abs() < 9_007_199_254_740_992.0 {
        serializer.serialize_i64(*seconds as i64)
    } else {
        serializer.serialize_f64(*seconds)
    }
}

impl GitHubHost {
    pub const DEFAULT_POLL_INTERVAL: f64 = 60.0;

    /// `QueryConfig.hostID == nil` の解決先として常に同一になるよう、idを固定する。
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

    /// URLに安全に埋め込めるホスト名のみを許可する(小文字英数字・ドット・ハイフン、任意で :ポート)。
    /// userinfo(@)やパス区切り等が紛れ込むと、URLパーサの解釈次第で意図しないホストへ
    /// リクエストが向かい得るため、UI層だけでなくモデル層でも拒否する
    pub fn is_valid_hostname(hostname: &str) -> bool {
        Self::split_host_and_port(hostname).is_some()
    }

    /// 検証済みのホスト名を、ホスト部とポートに分ける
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
                // Swiftの `Int(_:)` と同じく、先頭の "+" は受け付ける
                let number: i64 = text.parse().ok()?;
                Some(u16::try_from(number).ok().filter(|port| *port != 0)?)
            }
            None => None,
        };
        Some((host, port))
    }

    /// エンドポイントURLはホスト名から規約で導出する(個別入力はさせない)。
    /// 不正なホスト名は、必ず失敗する予約ドメイン(RFC 2606)に置き換える
    /// (通常は保存前の検証で拒否されている)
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

/// ホスト一覧の永続化。
pub struct HostStore {
    store: Arc<dyn KeyValueStore>,
}

impl HostStore {
    const KEY: &'static str = "hosts.v1";

    pub fn new(store: Arc<dyn KeyValueStore>) -> Self {
        Self { store }
    }

    /// 常にdotComを先頭に含める(未保存の場合は[dotCom]のみ)。
    /// 破損・旧データへの防御として、また同一ホストの二重ポーリングと通知の重複を防ぐため、
    /// 不正なホスト名と重複ホスト名(dotComとの重複を含む)は読み込み時に除外する。
    /// 保存済みdotComエントリからはホスト別設定のみを引き継ぎ、id・hostnameは固定する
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
        // dotComと異なるidでも、hostnameがgithub.comならエンドポイントはapi.github.com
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
        // userinfoの紛れ込み
        assert!(!GitHubHost::is_valid_hostname("ghes.example.com@evil.com"));
        assert!(!GitHubHost::is_valid_hostname("ghes.example.com/path"));
        assert!(!GitHubHost::is_valid_hostname("ghes.example.com?x"));
        assert!(!GitHubHost::is_valid_hostname("-lead.example.com"));
        assert!(!GitHubHost::is_valid_hostname("trail.example.com-"));
        // 小文字化はUI側の責務
        assert!(!GitHubHost::is_valid_hostname("Upper.Example.com"));
        assert!(!GitHubHost::is_valid_hostname("ghes.example.com:"));
        assert!(!GitHubHost::is_valid_hostname("ghes.example.com:abc"));
        assert!(!GitHubHost::is_valid_hostname("ghes.example.com:0"));
        assert!(!GitHubHost::is_valid_hostname("ghes.example.com:1:2"));
    }

    #[test]
    fn endpoint_with_invalid_hostname_falls_back_without_crashing() {
        // 検証をすり抜けた保存データがあってもクラッシュせず、必ず失敗するホストに落ちる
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

        // 整数の秒数は整数として、小数は小数として書く
        assert!(json(60.0).ends_with(r#""pollInterval":60}"#));
        assert!(json(0.0).ends_with(r#""pollInterval":0}"#));
        assert!(json(-30.0).ends_with(r#""pollInterval":-30}"#));
        assert!(json(90.5).ends_with(r#""pollInterval":90.5}"#));
        // 2^53 - 1までは整数。それ以上は浮動小数点として書く(i64へ変換すると意味が変わりうる)
        assert!(json(9_007_199_254_740_991.0).ends_with(r#""pollInterval":9007199254740991}"#));
        assert!(json(9_007_199_254_740_992.0).ends_with(r#""pollInterval":9007199254740992.0}"#));
        let huge: GitHubHost = serde_json::from_str(&json(1e300)).unwrap();
        assert_eq!(huge.poll_interval, 1e300);
        // 読み込みは整数も小数も受け付ける
        let decoded: GitHubHost = serde_json::from_str(&json(90.5)).unwrap();
        assert_eq!(decoded.poll_interval, 90.5);
    }

    #[test]
    fn decode_legacy_data_without_per_host_settings_uses_defaults() {
        // pollInterval(Phase 12)導入以前の保存データ。
        // 撤廃済みの旧キー(notifyOnNewNotification)が残っていても無視して読める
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

        // 同じホスト名の重複登録は先勝ち(二重ポーリング・通知の重複を防ぐ)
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
        // dotCom idのエントリのhostnameが書き換わっていても、設定だけ引き継いでid・hostnameは固定する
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
