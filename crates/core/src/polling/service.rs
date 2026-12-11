//! Orchestration of one tick (the Swift app's `Polling/PollingService.swift`).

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

/// Refreshes the token of a host that returned 401. The Swift app passed this as a closure (`refreshToken`).
/// At runtime the shell connects the TokenProvider. A failure is returned as `GitHubClientError` (`Token` for a token fetch failure)
#[async_trait]
pub trait TokenRefresher: Send + Sync {
    async fn refresh_token(&self, hostname: &str) -> Result<(), GitHubClientError>;
}

/// A `TokenRefresher` that does nothing (the default of the Swift app's `refreshToken`)
pub struct NoTokenRefresh;

#[async_trait]
impl TokenRefresher for NoTokenRefresh {
    async fn refresh_token(&self, _hostname: &str) -> Result<(), GitHubClientError> {
        Ok(())
    }
}

/// The source of the per-host client (the Swift app's `clientFor`)
pub type ClientFactory = Box<dyn Fn(&GitHubHost) -> Arc<dyn GitHubFetching> + Send + Sync>;

/// The source of the current time (the Swift app's `now`). The core never reads the clock directly, so the shell passes the real time
pub type Clock = Box<dyn Fn() -> DateTime<Utc> + Send + Sync>;

/// The lower bound on the wait until the next tick (prevents a busy loop)
const MIN_TICK_DELAY_SECONDS: f64 = 1.0;
/// The wait when no tick has run yet (the hosts are unknown)
const UNKNOWN_HOSTS_DELAY_SECONDS: f64 = 60.0;
/// A margin so that floating-point rounding does not drop a host that is due exactly now
const DUE_TOLERANCE_SECONDS: f64 = 0.5;
/// The upper bound on the absolute number of seconds accepted when adding to a date (about 31 years). Keeps it within i64 nanoseconds
const MAX_OFFSET_SECONDS: f64 = 1e9;

/// Orchestration of one tick: fetch per host, fill in from the previous values, detect diffs, update the snapshot.
/// A per-host failure (auth, outage, rate limit) is confined to the queries of that host,
/// and the other hosts keep polling. The whole tick fails only when every host fails (the snapshot is kept).
///
/// Holds the state that corresponds to the Swift app's actor. It is called with `&mut self`, so the caller (the shell) serializes calls
pub struct PollingService {
    client_for: ClientFactory,
    token_refresher: Arc<dyn TokenRefresher>,
    now: Clock,

    /// A cache of the per-host clients (rebuilt when the hostname changes)
    clients: HashMap<String, Arc<dyn GitHubFetching>>,
    previous_snapshot: Option<Snapshot>,
    /// For each query, "the host and search expression of the last successful fetch" (`baseline_key`).
    /// Used to detect a changed search expression, a changed host and a failed fetch.
    last_fetched_queries: HashMap<QueryId, String>,
    /// Which baseline's fetch result the items of each query in `previous_snapshot` came from.
    /// Diff events are limited to comparisons between the same baseline, so that returning to the original host
    /// after a failure (when the snapshot was emptied) does not notify every item again
    snapshot_baselines: HashMap<QueryId, String>,
    /// Fetch postponement due to a rate limit (per host; other hosts are not skipped)
    defer_until: HashMap<HostId, DateTime<Utc>>,
    /// The time of the last fetch attempt per host, whether it succeeded or failed. Used to schedule the per-host intervals
    last_fetched_at: HashMap<HostId, DateTime<Utc>>,
    /// The latest error per host (cleared by a successful fetch). Carried over so that a tick that skips the host
    /// while waiting for its deadline still shows the outage (hostIssues and the query's error row)
    last_error: HashMap<HostId, TickError>,
    /// The "hosts to fetch on the next tick" planned by `next_tick_delay`.
    /// None means all hosts (the first run, a forced refresh, and a direct call with no plan)
    planned_fetch: Option<HashSet<HostId>>,
    /// The host list passed to the latest tick (used by the deadline calculation of `next_tick_delay`)
    known_hosts: Vec<GitHubHost>,
}

/// A request to fetch one host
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

    /// A simple constructor for a single host (github.com). The same client is used for every host
    pub fn single_host(
        client: Arc<dyn GitHubFetching>,
        token_refresher: Arc<dyn TokenRefresher>,
        now: Clock,
    ) -> Self {
        Self::new(Box::new(move |_| Arc::clone(&client)), token_refresher, now)
    }

    pub async fn tick(&mut self, configs: &[QueryConfig], hosts: &[GitHubHost]) -> TickOutcome {
        // For hosts with the same id, only the first is used (definition order is kept)
        let mut seen_ids = HashSet::new();
        let hosts: Vec<&GitHubHost> = hosts
            .iter()
            .filter(|host| seen_ids.insert(host.id))
            .collect();
        let host_by_id: HashMap<HostId, &GitHubHost> =
            hosts.iter().map(|host| (host.id, *host)).collect();

        // Drops the carried-over state of hosts removed from the list (rate limit postponements, schedules and
        // clients are not kept, so the deadline calculation is no longer dragged along by a removed host)
        self.defer_until.retain(|id, _| host_by_id.contains_key(id));
        self.last_fetched_at
            .retain(|id, _| host_by_id.contains_key(id));
        self.last_error.retain(|id, _| host_by_id.contains_key(id));
        self.known_hosts = hosts.iter().map(|host| (*host).clone()).collect();
        let current_client_keys: HashSet<String> =
            hosts.iter().map(|host| client_key(host)).collect();
        self.clients
            .retain(|key, _| current_client_keys.contains(key));

        // Groups by host (definition order is kept). For queries of a host not in the list, apply shows an error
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

        // Chooses what to fetch. A host postponed by a rate limit does not call the API.
        // Of the others, only hosts that are planned (scheduled by next_tick_delay), due or never fetched are fetched,
        // and hosts before their deadline are skipped and keep their previous values.
        // With no plan (the first run, after invalidate_schedule, a direct call), all hosts are fetched as before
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

        // Fetch per host in parallel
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

        // Only when every host is in a failed state (failed now, or still waiting out its deadline or rate limit after a failure)
        // does the whole tick fail (the previous snapshot is kept). When a healthy host is being skipped,
        // it is shown as a partial outage in hostIssues and Updated is returned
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

    /// The seconds until the next deadline of any host (during a rate limit, the later of the deadline and the reset time).
    /// It also plans which hosts to fetch on the next tick (hosts whose deadline arrives by the wake-up time).
    /// The lower bound is 1 second (prevents a busy loop). When the hosts are unknown (no tick yet), it is 60 seconds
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
        // Leaves a small margin so that floating-point rounding does not drop a host that is due exactly now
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

    /// Fetches all hosts on the next tick (for applying a change to the query definitions or host settings immediately).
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

        // Maps the per-query fetch results (only for hosts that fetched successfully) onto the config
        let mut result_by_config_id: HashMap<QueryId, &QueryFetchResult> = HashMap::new();
        for (host_id, host_configs) in configs_by_host {
            let Some(fetch) = fetches.get(host_id) else {
                continue;
            };
            // If the counts differ (a violation of the GitHubFetching contract), falls back to filling in from previous values to avoid wrong attribution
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
        // So that updates inside the loop do not affect the result, the "known" check and the diff base use a copy of the values at the start of this tick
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
            // Only a query that fetched successfully with the same host and search expression up to the previous tick is "known"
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
                    // A failed fetch is filled in from the previous value (only if the host and search expression are unchanged; the baseline stays as is)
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
                // A host-level failure or a skip while waiting for the deadline. Fills in from the previous value and, during a failure, shows an error with the hostname
                // (A skip also keeps showing the latest error if one remains. A healthy skip has no error)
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

        // Drops the baseline of a query that was removed from the definitions
        let config_ids: HashSet<QueryId> = configs.iter().map(|config| config.id).collect();
        self.snapshot_baselines
            .retain(|id, _| config_ids.contains(id));

        // Makes a failing host visible to the UI (shows that the host's display is the previous value).
        // A host skipped while waiting for its deadline is also included if its latest error is unresolved.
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

        // A query whose previous snapshot items are not a fetch result of the current host and search expression is
        // excluded from the diff, so the base for "newly matched" is the first successful fetch after the change.
        // This excludes not only a change of host or search expression but also a recovery from the state emptied during a failure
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

/// Fetches one host. On 401, refreshes that host's token and retries once.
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
        // A token fetch failure (such as not being logged in to gh) is also treated as an auth error (it is returned from the client's token closure)
        GitHubClientError::Token(_) => TickError::Auth,
        GitHubClientError::RateLimited { reset_at } => TickError::RateLimited { until: *reset_at },
        GitHubClientError::Http { .. }
        | GitHubClientError::GraphQl(_)
        | GitHubClientError::Transport(_) => TickError::Network,
    }
}

/// Chooses the representative error when every host fails. When the caller receives auth, it stops polling permanently,
/// so auth is returned only when every host has an auth error (an auth failure of some hosts may be permanent, but
/// the failures of the remaining hosts are often temporary and can recover on the next tick).
/// Some host can resume at the earliest reset, so rateLimited returns that reset.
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

/// The key for the "known query" check. Including the host makes moving a query to another host
/// behave like a search expression change (events are suppressed for one tick and filling in from previous values stops)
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

/// Adds seconds to a date (the Swift `addingTimeInterval`). Out-of-range values are clamped to chrono's limits
fn offset(date: DateTime<Utc>, seconds: f64) -> DateTime<Utc> {
    let nanos = (seconds.clamp(-MAX_OFFSET_SECONDS, MAX_OFFSET_SECONDS) * 1e9) as i64;
    date.checked_add_signed(Duration::nanoseconds(nanos))
        .unwrap_or(if nanos >= 0 {
            DateTime::<Utc>::MAX_UTC
        } else {
            DateTime::<Utc>::MIN_UTC
        })
}

/// The seconds of `later - earlier` (the Swift `timeIntervalSince`)
fn seconds_between(later: DateTime<Utc>, earlier: DateTime<Utc>) -> f64 {
    let delta = later - earlier;
    match delta.num_nanoseconds() {
        Some(nanos) => nanos as f64 / 1e9,
        None => delta.num_milliseconds() as f64 / 1e3,
    }
}

#[cfg(test)]
mod tests;
