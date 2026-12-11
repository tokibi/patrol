//! 1tick分のオーケストレーション(Swift版の `Polling/PollingService.swift`)。

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use async_trait::async_trait;
use chrono::{DateTime, Duration, Utc};
use futures::future::join_all;

use super::snapshot_diff::{self, Event};
use crate::collections::first_by_key;
use crate::github::{GitHubClientError, GitHubFetching, QueryFetchResult};
use crate::hosts::GitHubHost;
use crate::ids::{HostId, QueryId};
use crate::models::{HostErrorKind, HostIssue, QueryError, QuerySnapshot, Snapshot};
use crate::queries::QueryConfig;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TickError {
    Network,
    Auth,
    RateLimited { until: Option<DateTime<Utc>> },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TickOutcome {
    Updated(Snapshot, Vec<Event>),
    Failed(TickError),
}

/// 401を受けたホストのトークンを更新する。Swift版ではクロージャ(`refreshToken`)で渡していた。
/// 実行時はシェルがTokenProviderをつなぐ。失敗は `GitHubClientError`(トークン取得失敗は `Token`)で返す
#[async_trait]
pub trait TokenRefresher: Send + Sync {
    async fn refresh_token(&self, hostname: &str) -> Result<(), GitHubClientError>;
}

/// 何もしない `TokenRefresher`(Swift版の `refreshToken` の既定値)
pub struct NoTokenRefresh;

#[async_trait]
impl TokenRefresher for NoTokenRefresh {
    async fn refresh_token(&self, _hostname: &str) -> Result<(), GitHubClientError> {
        Ok(())
    }
}

/// ホストごとのクライアントの生成元(Swift版の `clientFor`)
pub type ClientFactory = Box<dyn Fn(&GitHubHost) -> Arc<dyn GitHubFetching> + Send + Sync>;

/// 現在時刻の取得元(Swift版の `now`)。コアは時刻を直接読まないため、シェルが実時刻を渡す
pub type Clock = Box<dyn Fn() -> DateTime<Utc> + Send + Sync>;

/// 次のtickまでの待ち時間の下限(ビジーループ防止)
const MIN_TICK_DELAY_SECONDS: f64 = 1.0;
/// tick未実行(ホスト不明)のときの待ち時間
const UNKNOWN_HOSTS_DELAY_SECONDS: f64 = 60.0;
/// 浮動小数の丸めで期限ちょうどのホストが漏れないようにする余裕
const DUE_TOLERANCE_SECONDS: f64 = 0.5;
/// 日時への加算で受け付ける秒数の絶対値の上限(約31年)。i64のナノ秒に収める
const MAX_OFFSET_SECONDS: f64 = 1e9;

/// 1tick分のオーケストレーション: ホスト別に取得 → 前回値補完 → 差分検出 → スナップショット更新。
/// ホスト単位の失敗(認証・障害・レート制限)はそのホストのクエリのみに閉じ込め、
/// 他ホストはポーリングを続ける。全ホスト失敗時のみtick全体の失敗にする(スナップショットは保持)。
///
/// Swift版のactorに相当する状態を持つ。`&mut self` で呼ぶため、呼び出し側(シェル)が直列化する
pub struct PollingService {
    client_for: ClientFactory,
    token_refresher: Arc<dyn TokenRefresher>,
    now: Clock,

    /// ホスト別クライアントのキャッシュ(hostnameが変わった場合は作り直す)
    clients: HashMap<String, Arc<dyn GitHubFetching>>,
    previous_snapshot: Option<Snapshot>,
    /// クエリごとの「最後に取得へ成功したホスト+検索式」(`baseline_key`)。
    /// 検索式変更・ホスト変更・取得失敗の判定に使う。
    last_fetched_queries: HashMap<QueryId, String>,
    /// `previous_snapshot` の各クエリのitemsがどのベースラインの取得結果か。
    /// 取得失敗中に空になったスナップショットを基準に、元のホストへ戻した際に全アイテムを
    /// 再通知しないよう、差分イベントは「同じベースライン同士」の比較に限定する
    snapshot_baselines: HashMap<QueryId, String>,
    /// レート制限による取得延期(ホスト単位。他ホストはスキップしない)
    defer_until: HashMap<HostId, DateTime<Utc>>,
    /// ホスト別の最終取得試行時刻(成功・失敗を問わず)。ホスト別間隔のスケジューリングに使う
    last_fetched_at: HashMap<HostId, DateTime<Utc>>,
    /// ホスト別の直近エラー(取得成功で解消)。期限待ちでスキップ中のtickでも
    /// 障害表示(hostIssues・クエリのエラー行)を維持するために持ち越す
    last_error: HashMap<HostId, TickError>,
    /// `next_tick_delay` が計画した「次のtickで取得するホスト」。
    /// None = 全ホスト対象(初回・強制更新・計画なしの直接呼び出し)
    planned_fetch: Option<HashSet<HostId>>,
    /// 直近のtickに渡されたホスト一覧(`next_tick_delay` の期限計算に使う)
    known_hosts: Vec<GitHubHost>,
}

/// 1ホスト分の取得の依頼
struct FetchJob {
    host_id: HostId,
    hostname: String,
    client: Arc<dyn GitHubFetching>,
    configs: Vec<QueryConfig>,
}

impl PollingService {
    pub fn new(
        client_for: ClientFactory,
        token_refresher: Arc<dyn TokenRefresher>,
        now: Clock,
    ) -> Self {
        Self {
            client_for,
            token_refresher,
            now,
            clients: HashMap::new(),
            previous_snapshot: None,
            last_fetched_queries: HashMap::new(),
            snapshot_baselines: HashMap::new(),
            defer_until: HashMap::new(),
            last_fetched_at: HashMap::new(),
            last_error: HashMap::new(),
            planned_fetch: None,
            known_hosts: Vec::new(),
        }
    }

    /// 単一ホスト(github.com)構成の簡便な生成。どのホストにも同じクライアントを使う
    pub fn single_host(
        client: Arc<dyn GitHubFetching>,
        token_refresher: Arc<dyn TokenRefresher>,
        now: Clock,
    ) -> Self {
        Self::new(Box::new(move |_| Arc::clone(&client)), token_refresher, now)
    }

    pub async fn tick(&mut self, configs: &[QueryConfig], hosts: &[GitHubHost]) -> TickOutcome {
        // 同じidのホストは先頭だけを使う(定義順は維持する)
        let mut seen_ids = HashSet::new();
        let hosts: Vec<&GitHubHost> = hosts
            .iter()
            .filter(|host| seen_ids.insert(host.id))
            .collect();
        let host_by_id: HashMap<HostId, &GitHubHost> =
            hosts.iter().map(|host| (host.id, *host)).collect();

        // 一覧から削除されたホストの持ち越し状態は破棄する(レート制限延期・スケジュール・
        // クライアントを残さないため、期限計算も削除済みホストに引きずられなくなる)
        self.defer_until.retain(|id, _| host_by_id.contains_key(id));
        self.last_fetched_at
            .retain(|id, _| host_by_id.contains_key(id));
        self.last_error.retain(|id, _| host_by_id.contains_key(id));
        self.known_hosts = hosts.iter().map(|host| (*host).clone()).collect();
        let current_client_keys: HashSet<String> =
            hosts.iter().map(|host| client_key(host)).collect();
        self.clients
            .retain(|key, _| current_client_keys.contains(key));

        // ホスト別にグループ化する(定義順は維持する)。一覧にないホストのクエリは、applyでエラーを表示する
        let mut configs_by_host: HashMap<HostId, Vec<QueryConfig>> = HashMap::new();
        for config in configs {
            let host_id = config.host_id.unwrap_or(GitHubHost::DOT_COM_ID);
            if !host_by_id.contains_key(&host_id) {
                continue;
            }
            configs_by_host
                .entry(host_id)
                .or_default()
                .push(config.clone());
        }

        // 取得対象の選定。レート制限延期中のホストはAPIを呼ばない。
        // それ以外は「計画対象(next_tick_delayが立てた予定)・期限到来・未取得」のホストのみ取得し、
        // 期限前のホストはスキップして前回値を保持する。
        // 計画がない場合(初回・invalidate_schedule後・直接呼び出し)は、従来通り全ホストを取得する
        let plan = self.planned_fetch.take();
        let mut fetch_targets: Vec<&GitHubHost> = Vec::new();
        for host in &hosts {
            if let Some(until) = self.defer_until.get(&host.id).copied() {
                if (self.now)() < until {
                    self.last_error
                        .insert(host.id, TickError::RateLimited { until: Some(until) });
                    continue;
                }
            }
            let is_due = plan.is_none()
                || plan.as_ref().is_some_and(|plan| plan.contains(&host.id))
                || match self.last_fetched_at.get(&host.id).copied() {
                    Some(fetched_at) => (self.now)() >= offset(fetched_at, host.poll_interval),
                    None => true,
                };
            if !is_due {
                continue;
            }
            self.defer_until.remove(&host.id);
            fetch_targets.push(host);
        }

        // ホスト単位で並列取得
        let jobs: Vec<FetchJob> = fetch_targets
            .iter()
            .map(|host| FetchJob {
                host_id: host.id,
                hostname: host.hostname.clone(),
                client: self.client(host),
                configs: configs_by_host.get(&host.id).cloned().unwrap_or_default(),
            })
            .collect();
        let refresher = Arc::clone(&self.token_refresher);
        let results = join_all(jobs.into_iter().map(|job| {
            let refresher = Arc::clone(&refresher);
            async move {
                let result = fetch_host(
                    job.client.as_ref(),
                    &job.hostname,
                    &job.configs,
                    refresher.as_ref(),
                )
                .await;
                (job.host_id, result)
            }
        }))
        .await;

        let mut fetches: HashMap<HostId, Vec<QueryFetchResult>> = HashMap::new();
        for (host_id, result) in results {
            self.last_fetched_at.insert(host_id, (self.now)());
            match result {
                Ok(queries) => {
                    fetches.insert(host_id, queries);
                    self.last_error.remove(&host_id);
                }
                Err(error) => {
                    if let TickError::RateLimited { until } = &error {
                        match until {
                            Some(until) => {
                                self.defer_until.insert(host_id, *until);
                            }
                            None => {
                                self.defer_until.remove(&host_id);
                            }
                        }
                    }
                    self.last_error.insert(host_id, error);
                }
            }
        }

        // 全ホストが失敗状態(今回失敗、または失敗のまま期限・レート制限を待機中)の場合のみ
        // tick全体の失敗にする(前回スナップショットを保持)。健全なホストがスキップ中の場合は、
        // 部分障害としてhostIssuesで可視化しつつ Updated を返す
        if fetches.is_empty()
            && !hosts.is_empty()
            && hosts
                .iter()
                .all(|host| self.last_error.contains_key(&host.id))
        {
            let errors: Vec<&TickError> = hosts
                .iter()
                .filter_map(|host| self.last_error.get(&host.id))
                .collect();
            return TickOutcome::Failed(worst_error(&errors));
        }

        let (snapshot, events) = self.apply(configs, &hosts, &configs_by_host, &fetches);
        TickOutcome::Updated(snapshot, events)
    }

    /// 次にいずれかのホストの期限(レート制限中は解除時刻との遅い方)が来るまでの秒数。
    /// 併せて次のtickで取得するホストを計画する(起床時刻までに期限が来るホスト)。
    /// 下限1秒(ビジーループ防止)。ホスト不明(tick未実行)時は60秒
    pub fn next_tick_delay(&mut self) -> f64 {
        if self.known_hosts.is_empty() {
            return UNKNOWN_HOSTS_DELAY_SECONDS;
        }
        let reference = (self.now)();
        let attempts: Vec<(HostId, DateTime<Utc>)> = self
            .known_hosts
            .iter()
            .map(|host| (host.id, self.next_attempt(host)))
            .collect();
        let earliest = attempts
            .iter()
            .map(|(_, attempt)| *attempt)
            .min()
            .unwrap_or(reference);
        let wake = earliest.max(offset(reference, MIN_TICK_DELAY_SECONDS));
        // 浮動小数の丸めで期限ちょうどのホストが漏れないよう、僅かな余裕を持たせる
        let limit = offset(wake, DUE_TOLERANCE_SECONDS);
        self.planned_fetch = Some(
            attempts
                .iter()
                .filter(|(_, attempt)| *attempt <= limit)
                .map(|(id, _)| *id)
                .collect(),
        );
        seconds_between(wake, reference)
    }

    /// 次のtickで全ホストを取得する(クエリ定義・ホスト設定変更の即時反映用)。
    pub fn invalidate_schedule(&mut self) {
        self.planned_fetch = None;
    }

    fn next_attempt(&self, host: &GitHubHost) -> DateTime<Utc> {
        let fetched_at = self
            .last_fetched_at
            .get(&host.id)
            .copied()
            .unwrap_or(DateTime::<Utc>::MIN_UTC);
        let due = offset(fetched_at, host.poll_interval);
        match self.defer_until.get(&host.id) {
            Some(deferred) => due.max(*deferred),
            None => due,
        }
    }

    fn client(&mut self, host: &GitHubHost) -> Arc<dyn GitHubFetching> {
        let key = client_key(host);
        if let Some(cached) = self.clients.get(&key) {
            return Arc::clone(cached);
        }
        let client = (self.client_for)(host);
        self.clients.insert(key, Arc::clone(&client));
        client
    }

    fn apply(
        &mut self,
        configs: &[QueryConfig],
        hosts: &[&GitHubHost],
        configs_by_host: &HashMap<HostId, Vec<QueryConfig>>,
        fetches: &HashMap<HostId, Vec<QueryFetchResult>>,
    ) -> (Snapshot, Vec<Event>) {
        let host_by_id: HashMap<HostId, &GitHubHost> =
            hosts.iter().map(|host| (host.id, *host)).collect();
        let host_errors = self.last_error.clone();

        // クエリ単位の取得結果(取得に成功したホストの分のみ)をconfigに対応付ける
        let mut result_by_config_id: HashMap<QueryId, &QueryFetchResult> = HashMap::new();
        for (host_id, host_configs) in configs_by_host {
            let Some(fetch) = fetches.get(host_id) else {
                continue;
            };
            // 件数不一致(GitHubFetching実装の契約違反)の場合は、誤帰属を避けるため前回値での補完に回す
            if fetch.len() != host_configs.len() {
                continue;
            }
            for (config, result) in host_configs.iter().zip(fetch) {
                result_by_config_id.insert(config.id, result);
            }
        }

        let previous_queries = first_by_key(
            self.previous_snapshot
                .iter()
                .flat_map(|snapshot| snapshot.queries.iter()),
            |query: &QuerySnapshot| query.id,
        );
        // ループ内の更新に影響されないよう、「既知」判定と差分の基準にはこのtick開始時点の値のコピーを使う
        let known_queries = self.last_fetched_queries.clone();
        let baselines_at_start = self.snapshot_baselines.clone();

        let mut queries: Vec<QuerySnapshot> = Vec::new();
        for config in configs {
            let host_id = config.host_id.unwrap_or(GitHubHost::DOT_COM_ID);
            let Some(host) = host_by_id.get(&host_id) else {
                queries.push(QuerySnapshot {
                    id: config.id,
                    items: Vec::new(),
                    error: Some(QueryError::HostNotFound),
                });
                self.snapshot_baselines.remove(&config.id);
                continue;
            };
            // 前tickまでに同じホスト+検索式で取得に成功しているクエリのみが「既知」
            let key = baseline_key(config);
            let is_known = known_queries.get(&config.id) == Some(&key);
            let previous_items = || {
                previous_queries
                    .get(&config.id)
                    .map(|query| query.items.clone())
                    .unwrap_or_default()
            };

            if let Some(result) = result_by_config_id.get(&config.id) {
                let items = if let Some(fetched) = &result.items {
                    self.last_fetched_queries.insert(config.id, key.clone());
                    self.snapshot_baselines.insert(config.id, key);
                    fetched.clone()
                } else if is_known {
                    // 取得失敗は前回値で補完(ホスト・検索式が変わっていない場合のみ。基準もそのまま)
                    previous_items()
                } else {
                    self.snapshot_baselines.remove(&config.id);
                    Vec::new()
                };
                queries.push(QuerySnapshot {
                    id: config.id,
                    items,
                    error: result
                        .error_message
                        .clone()
                        .map(|message| QueryError::Search { message }),
                });
            } else {
                // ホスト単位の失敗・期限待ちスキップ。前回値で補完し、失敗中はホスト名入りのエラーを表示する
                // (スキップ中も直近エラーが残っていれば表示を維持する。健全なスキップはエラーなし)
                let error = host_errors.get(&host_id).map(|error| QueryError::Host {
                    kind: host_error_kind(error),
                    hostname: host.hostname.clone(),
                });
                if !is_known {
                    self.snapshot_baselines.remove(&config.id);
                }
                queries.push(QuerySnapshot {
                    id: config.id,
                    items: if is_known {
                        previous_items()
                    } else {
                        Vec::new()
                    },
                    error,
                });
            }
        }

        // 定義から削除されたクエリの基準は破棄する
        let config_ids: HashSet<QueryId> = configs.iter().map(|config| config.id).collect();
        self.snapshot_baselines
            .retain(|id, _| config_ids.contains(id));

        // 失敗中のホストをUI向けに可視化する(該当ホストの表示が前回値であることを示す)。
        // 期限待ちでスキップ中のホストも、直近エラーが未解消の場合は含める。
        let mut host_issues: Vec<HostIssue> = hosts
            .iter()
            .filter_map(|host| {
                let error = host_errors.get(&host.id)?;
                Some(HostIssue {
                    host_id: host.id,
                    hostname: host.hostname.clone(),
                    kind: host_error_kind(error),
                })
            })
            .collect();
        host_issues.sort_by(|a, b| a.hostname.cmp(&b.hostname));

        let snapshot = Snapshot {
            queries,
            host_issues,
        };

        // 前回スナップショットのitemsが現在のホスト+検索式の取得結果でないクエリは
        // 差分の対象から外すため、「新しくマッチした」の基準は変更後に初めて成功した取得結果になる。
        // ホスト・検索式の変更だけでなく、取得失敗中に空になった状態からの復帰もここで除外される
        let effective_old = self.previous_snapshot.clone().map(|mut old| {
            let config_by_id = first_by_key(configs, |config: &QueryConfig| config.id);
            old.queries.retain(|query| {
                let Some(config) = config_by_id.get(&query.id) else {
                    return false;
                };
                baselines_at_start.get(&query.id) == Some(&baseline_key(config))
            });
            old
        });

        let events = snapshot_diff::events(effective_old.as_ref(), &snapshot, configs);
        self.previous_snapshot = Some(snapshot.clone());
        (snapshot, events)
    }
}

fn client_key(host: &GitHubHost) -> String {
    format!("{}:{}", host.id, host.hostname)
}

/// 1ホスト分の取得。401の場合は、該当ホストのトークンをリフレッシュして1回だけリトライする。
async fn fetch_host(
    client: &dyn GitHubFetching,
    hostname: &str,
    configs: &[QueryConfig],
    refresher: &dyn TokenRefresher,
) -> Result<Vec<QueryFetchResult>, TickError> {
    match client.fetch_queries(configs).await {
        Ok(queries) => Ok(queries),
        Err(GitHubClientError::Unauthorized) => {
            refresher
                .refresh_token(hostname)
                .await
                .map_err(|error| tick_error(&error))?;
            client
                .fetch_queries(configs)
                .await
                .map_err(|error| tick_error(&error))
        }
        Err(error) => Err(tick_error(&error)),
    }
}

fn tick_error(error: &GitHubClientError) -> TickError {
    match error {
        GitHubClientError::Unauthorized => TickError::Auth,
        // トークン取得失敗(gh未ログイン等)も認証エラーとして扱う(クライアントのtokenクロージャから返る)
        GitHubClientError::Token(_) => TickError::Auth,
        GitHubClientError::RateLimited { reset_at } => TickError::RateLimited { until: *reset_at },
        GitHubClientError::Http { .. }
        | GitHubClientError::GraphQl(_)
        | GitHubClientError::Transport(_) => TickError::Network,
    }
}

/// 全ホスト失敗の代表エラーを選ぶ。呼び出し側はauthを受けるとポーリングを恒久停止するため、
/// authは全ホストがauthの場合のみ返す(一部ホストのauth失敗は恒常的でも、
/// 残りのホストの失敗は一時的なことが多く、次のtickで回復し得る)。
/// 最も早いresetの時点でいずれかのホストが再開できるため、rateLimitedはそのresetを返す。
fn worst_error(errors: &[&TickError]) -> TickError {
    if !errors.is_empty() && errors.iter().all(|error| **error == TickError::Auth) {
        return TickError::Auth;
    }
    let mut has_rate_limit = false;
    let mut earliest_reset: Option<DateTime<Utc>> = None;
    for error in errors {
        if let TickError::RateLimited { until } = error {
            has_rate_limit = true;
            if let Some(until) = until {
                earliest_reset =
                    Some(earliest_reset.map_or(*until, |earliest| earliest.min(*until)));
            }
        }
    }
    if has_rate_limit {
        TickError::RateLimited {
            until: earliest_reset,
        }
    } else {
        TickError::Network
    }
}

/// 「既知クエリ」判定のキー。ホストを含めることで、ホストの付け替えも
/// 検索式変更と同じ扱い(1tickのイベント抑制+前回値補完の停止)になる
fn baseline_key(config: &QueryConfig) -> String {
    format!(
        "{}:{}",
        config.host_id.unwrap_or(GitHubHost::DOT_COM_ID),
        config.search_query
    )
}

fn host_error_kind(error: &TickError) -> HostErrorKind {
    match error {
        TickError::Auth => HostErrorKind::Auth,
        TickError::RateLimited { .. } => HostErrorKind::RateLimited,
        TickError::Network => HostErrorKind::Network,
    }
}

/// 日時に秒数を足す(Swiftの `addingTimeInterval`)。範囲外はchronoの端に丸める
fn offset(date: DateTime<Utc>, seconds: f64) -> DateTime<Utc> {
    let nanos = (seconds.clamp(-MAX_OFFSET_SECONDS, MAX_OFFSET_SECONDS) * 1e9) as i64;
    date.checked_add_signed(Duration::nanoseconds(nanos))
        .unwrap_or(if nanos >= 0 {
            DateTime::<Utc>::MAX_UTC
        } else {
            DateTime::<Utc>::MIN_UTC
        })
}

/// `later - earlier` の秒数(Swiftの `timeIntervalSince`)
fn seconds_between(later: DateTime<Utc>, earlier: DateTime<Utc>) -> f64 {
    let delta = later - earlier;
    match delta.num_nanoseconds() {
        Some(nanos) => nanos as f64 / 1e9,
        None => delta.num_milliseconds() as f64 / 1e3,
    }
}

#[cfg(test)]
mod tests;
