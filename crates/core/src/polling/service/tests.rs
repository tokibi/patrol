use std::collections::VecDeque;
use std::future::Future;
use std::sync::Mutex;

use proptest::prelude::*;

use super::*;
use crate::channels::ChannelConfig;
use crate::github::TokenError;
use crate::models::{HostErrorKind, QueryError, Snapshot, WorkItem};
use crate::test_data::{self, at};
use crate::test_support as td;

type FetchResult = Result<Vec<QueryFetchResult>, GitHubClientError>;

/// A `GitHubFetching` test double whose result sequence can be swapped. Records the call count and the queries passed in.
/// Panics if called with an empty result sequence (if a host before its deadline is fetched by mistake, this is caught as a missing enqueue)
#[derive(Default)]
struct MockClient {
    state: Mutex<MockState>,
}

#[derive(Default)]
struct MockState {
    queries_results: VecDeque<FetchResult>,
    queries_call_count: usize,
    received_query_configs: Vec<Vec<QueryConfig>>,
}

impl MockClient {
    fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }

    fn enqueue(&self, result: FetchResult) {
        self.state.lock().unwrap().queries_results.push_back(result);
    }

    fn enqueue_empty(&self, times: usize) {
        for _ in 0..times {
            self.enqueue(Ok(fetched(vec![])));
        }
    }

    fn call_count(&self) -> usize {
        self.state.lock().unwrap().queries_call_count
    }

    fn received(&self) -> Vec<Vec<QueryConfig>> {
        self.state.lock().unwrap().received_query_configs.clone()
    }
}

#[async_trait]
impl GitHubFetching for MockClient {
    async fn viewer_login(&self) -> Result<String, GitHubClientError> {
        Ok("tester".to_owned())
    }

    async fn fetch_queries(&self, configs: &[QueryConfig]) -> FetchResult {
        let mut state = self.state.lock().unwrap();
        state.queries_call_count += 1;
        state.received_query_configs.push(configs.to_vec());
        state
            .queries_results
            .pop_front()
            .expect("MockClientの結果が足りない(期限前のホストを取得した)")
    }
}

/// A successful fetch for one query
fn fetched(items: Vec<WorkItem>) -> Vec<QueryFetchResult> {
    vec![QueryFetchResult {
        items: Some(items),
        error_message: None,
    }]
}

fn offline() -> FetchResult {
    Err(GitHubClientError::Transport(
        "The Internet connection appears to be offline.".to_owned(),
    ))
}

fn rate_limited(reset_at: DateTime<Utc>) -> FetchResult {
    Err(GitHubClientError::RateLimited {
        reset_at: Some(reset_at),
    })
}

fn unauthorized() -> FetchResult {
    Err(GitHubClientError::Unauthorized)
}

/// A clock whose time can be swapped
#[derive(Clone)]
struct MutableClock(Arc<Mutex<DateTime<Utc>>>);

impl MutableClock {
    fn new(now: DateTime<Utc>) -> Self {
        Self(Arc::new(Mutex::new(now)))
    }

    fn advance_to(&self, date: DateTime<Utc>) {
        *self.0.lock().unwrap() = date;
    }

    fn clock(&self) -> Clock {
        let shared = Arc::clone(&self.0);
        Box::new(move || *shared.lock().unwrap())
    }
}

/// A fixed clock for tests that does not depend on the time of the call
fn fixed_clock() -> Clock {
    Box::new(|| at(1_800_000_000))
}

/// Records the hostname to refresh. Returns the failure if `failure` is set
#[derive(Default)]
struct RecordingRefresher {
    hostnames: Mutex<Vec<String>>,
    failure: Option<GitHubClientError>,
}

impl RecordingRefresher {
    fn recorded(&self) -> Vec<String> {
        self.hostnames.lock().unwrap().clone()
    }
}

#[async_trait]
impl TokenRefresher for RecordingRefresher {
    async fn refresh_token(&self, hostname: &str) -> Result<(), GitHubClientError> {
        self.hostnames.lock().unwrap().push(hostname.to_owned());
        match &self.failure {
            Some(error) => Err(error.clone()),
            None => Ok(()),
        }
    }
}

fn run<F: Future>(future: F) -> F::Output {
    futures::executor::block_on(future)
}

fn sec() -> QueryConfig {
    test_data::query()
}

fn empty_query() -> QuerySnapshot {
    td::query_snapshot(sec().id, vec![])
}

fn single_service(client: &Arc<MockClient>) -> PollingService {
    PollingService::single_host(client.clone(), Arc::new(NoTokenRefresh), fixed_clock())
}

fn dot_com_only() -> Vec<GitHubHost> {
    vec![GitHubHost::dot_com()]
}

fn tick_single(service: &mut PollingService, configs: &[QueryConfig]) -> TickOutcome {
    run(service.tick(configs, &dot_com_only()))
}

fn updated(outcome: TickOutcome) -> (Snapshot, Vec<Event>) {
    match outcome {
        TickOutcome::Updated(snapshot, events) => (snapshot, events),
        TickOutcome::Failed(error) => panic!("expected Updated, got Failed({error:?})"),
    }
}

fn new_match(query: &QueryConfig, item: &WorkItem) -> Event {
    Event::NewMatch {
        query: query.clone(),
        item: item.clone(),
    }
}

#[test]
fn two_successful_ticks_detect_diff() {
    let pr_a = td::pr_item("A");
    let client = MockClient::new();
    client.enqueue(Ok(fetched(vec![])));
    client.enqueue(Ok(fetched(vec![pr_a.clone()])));
    let mut service = single_service(&client);

    let first = tick_single(&mut service, &[sec()]);
    let second = tick_single(&mut service, &[sec()]);

    assert_eq!(
        first,
        TickOutcome::Updated(td::snapshot(vec![empty_query()]), vec![])
    );
    assert_eq!(
        second,
        TickOutcome::Updated(
            td::snapshot(vec![td::query_snapshot(sec().id, vec![pr_a.clone()])]),
            vec![new_match(&sec(), &pr_a)]
        )
    );
}

#[test]
fn query_fetch_failure_is_compensated_from_previous_snapshot() {
    let pr_m = td::pr_item("M");
    let client = MockClient::new();
    client.enqueue(Ok(fetched(vec![pr_m.clone()])));
    client.enqueue(Ok(vec![QueryFetchResult {
        items: None,
        error_message: Some("timeout".to_owned()),
    }]));
    let mut service = single_service(&client);

    tick_single(&mut service, &[sec()]);
    let (snapshot, events) = updated(tick_single(&mut service, &[sec()]));

    assert_eq!(
        snapshot.queries[0].items,
        vec![pr_m],
        "取得失敗は前回値で補完"
    );
    assert_eq!(
        snapshot.queries[0].error.as_ref(),
        Some(&QueryError::Search {
            message: "timeout".to_owned()
        })
    );
    assert_eq!(events, vec![]);
}

#[test]
fn query_change_suppresses_events_for_one_tick() {
    let pr_x = td::pr_item("X");
    let pr_y = td::pr_item("Y");
    let changed = QueryConfig {
        search_query: "is:open is:pr review-requested:@me label:need_review".to_owned(),
        ..sec()
    };
    let client = MockClient::new();
    client.enqueue(Ok(fetched(vec![])));
    client.enqueue(Ok(fetched(vec![pr_x.clone()])));
    client.enqueue(Ok(fetched(vec![pr_x.clone(), pr_y.clone()])));
    let mut service = single_service(&client);

    tick_single(&mut service, &[sec()]);
    let after_change = tick_single(&mut service, std::slice::from_ref(&changed));
    let next_tick = tick_single(&mut service, std::slice::from_ref(&changed));

    let (snapshot, events) = updated(after_change);
    assert_eq!(
        snapshot.queries[0].items,
        vec![pr_x],
        "変更直後も取得結果は表示される"
    );
    assert_eq!(events, vec![], "検索式変更直後のtickは通知しない");

    let (_, next_events) = updated(next_tick);
    assert_eq!(
        next_events,
        vec![new_match(&changed, &pr_y)],
        "次のtickからは差分が出る"
    );
}

#[test]
fn failed_first_fetch_of_new_query_does_not_become_baseline() {
    let pr_x = td::pr_item("X");
    let client = MockClient::new();
    // The first fetch of the new query fails with an invalid search expression, then the successful fetch becomes the baseline
    client.enqueue(Ok(vec![QueryFetchResult {
        items: None,
        error_message: Some("invalid query".to_owned()),
    }]));
    client.enqueue(Ok(fetched(vec![pr_x])));
    let mut service = single_service(&client);

    let first = tick_single(&mut service, &[sec()]);
    let second = tick_single(&mut service, &[sec()]);

    let (first_snapshot, first_events) = updated(first);
    assert_eq!(first_snapshot.queries[0].items, vec![]);
    assert_eq!(
        first_snapshot.queries[0].error.as_ref(),
        Some(&QueryError::Search {
            message: "invalid query".to_owned()
        })
    );
    assert_eq!(first_events, vec![]);

    let (_, second_events) = updated(second);
    assert_eq!(
        second_events,
        vec![],
        "失敗後の初回成功はbaseline(通知しない)"
    );
}

#[test]
fn network_error_keeps_snapshot_and_diffs_against_pre_failure_state() {
    let pr_a = td::pr_item("A");
    let client = MockClient::new();
    client.enqueue(Ok(fetched(vec![])));
    client.enqueue(offline());
    client.enqueue(Ok(fetched(vec![pr_a.clone()])));
    let mut service = single_service(&client);

    tick_single(&mut service, &[sec()]);
    let failed = tick_single(&mut service, &[sec()]);
    let recovered = tick_single(&mut service, &[sec()]);

    assert_eq!(failed, TickOutcome::Failed(TickError::Network));
    let (_, events) = updated(recovered);
    assert_eq!(
        events,
        vec![new_match(&sec(), &pr_a)],
        "復帰後は失敗前との差分でイベントが出る"
    );
}

#[test]
fn unauthorized_refreshes_token_and_retries_once() {
    let client = MockClient::new();
    client.enqueue(unauthorized());
    client.enqueue(Ok(fetched(vec![])));
    let refresher = Arc::new(RecordingRefresher::default());
    let mut service = PollingService::single_host(client.clone(), refresher.clone(), fixed_clock());

    let outcome = tick_single(&mut service, &[sec()]);

    assert_eq!(
        outcome,
        TickOutcome::Updated(td::snapshot(vec![empty_query()]), vec![])
    );
    assert_eq!(refresher.recorded().len(), 1);
    assert_eq!(client.call_count(), 2);
}

#[test]
fn unauthorized_twice_fails_with_auth() {
    let client = MockClient::new();
    client.enqueue(unauthorized());
    client.enqueue(unauthorized());
    let refresher = Arc::new(RecordingRefresher::default());
    let mut service = PollingService::single_host(client.clone(), refresher.clone(), fixed_clock());

    let outcome = tick_single(&mut service, &[sec()]);

    assert_eq!(outcome, TickOutcome::Failed(TickError::Auth));
    assert_eq!(refresher.recorded().len(), 1, "リトライは1回だけ");
}

#[test]
fn rate_limit_defers_api_calls_until_reset() {
    let t0 = at(1_780_000_000);
    let reset_at = t0 + Duration::seconds(100);
    let clock = MutableClock::new(t0);
    let client = MockClient::new();
    client.enqueue(rate_limited(reset_at));
    client.enqueue(Ok(fetched(vec![])));
    let mut service =
        PollingService::single_host(client.clone(), Arc::new(NoTokenRefresh), clock.clock());

    let limited = tick_single(&mut service, &[sec()]);
    assert_eq!(
        limited,
        TickOutcome::Failed(TickError::RateLimited {
            until: Some(reset_at)
        })
    );

    clock.advance_to(t0 + Duration::seconds(10));
    let deferred = tick_single(&mut service, &[sec()]);
    assert_eq!(
        deferred,
        TickOutcome::Failed(TickError::RateLimited {
            until: Some(reset_at)
        })
    );
    assert_eq!(client.call_count(), 1, "reset前のtickはAPIを呼ばない");

    clock.advance_to(t0 + Duration::seconds(200));
    let resumed = tick_single(&mut service, &[sec()]);
    assert_eq!(
        resumed,
        TickOutcome::Updated(td::snapshot(vec![empty_query()]), vec![])
    );
}

#[test]
fn next_tick_delay_has_a_floor_when_overdue() {
    let t0 = at(1_800_000_000);
    let clock = MutableClock::new(t0);
    let client = MockClient::new();
    client.enqueue(Ok(fetched(vec![])));
    let mut service =
        PollingService::single_host(client.clone(), Arc::new(NoTokenRefresh), clock.clock());

    tick_single(&mut service, &[sec()]);
    clock.advance_to(t0 + Duration::seconds(500));

    assert_eq!(
        service.next_tick_delay(),
        1.0,
        "期限超過でも最低1秒は待つ(ビジーループ防止)"
    );
}

// MARK: - Multiple hosts

fn ghes_host() -> GitHubHost {
    GitHubHost::new(
        HostId::from_u128(0xBBBB_BBBB_0000_4000_8000_0000_0000_0001),
        "ghes.example.com",
    )
}

/// A GHES host with pollInterval 300. If a host that should be skipped is fetched by mistake, it panics
/// on MockClient's empty queue, so a missing enqueue acts as the guard
fn slow_ghes() -> GitHubHost {
    GitHubHost {
        poll_interval: 300.0,
        ..ghes_host()
    }
}

fn hosts() -> Vec<GitHubHost> {
    vec![GitHubHost::dot_com(), ghes_host()]
}

fn com_query() -> QueryConfig {
    td::query_with(0x10, "github.com側", ChannelConfig::MUTED_CHANNEL_ID)
}

fn ghes_query() -> QueryConfig {
    QueryConfig {
        host_id: Some(ghes_host().id),
        ..td::query_with(0x20, "GHES側", ChannelConfig::MUTED_CHANNEL_ID)
    }
}

fn configs() -> Vec<QueryConfig> {
    vec![com_query(), ghes_query()]
}

/// A service that uses two clients, one for github.com and one for GHES
struct MultiHost {
    dot_com: Arc<MockClient>,
    ghes: Arc<MockClient>,
}

impl MultiHost {
    fn new() -> Self {
        Self {
            dot_com: MockClient::new(),
            ghes: MockClient::new(),
        }
    }

    fn service(&self) -> PollingService {
        self.service_with(Arc::new(NoTokenRefresh), fixed_clock())
    }

    fn service_with(&self, refresher: Arc<dyn TokenRefresher>, clock: Clock) -> PollingService {
        let dot_com = self.dot_com.clone();
        let ghes = self.ghes.clone();
        let ghes_id = ghes_host().id;
        PollingService::new(
            Box::new(move |host| {
                if host.id == ghes_id {
                    ghes.clone()
                } else {
                    dot_com.clone()
                }
            }),
            refresher,
            clock,
        )
    }
}

#[test]
fn groups_configs_by_host_and_merges_in_config_order() {
    let pr_a = td::pr_item("A");
    let pr_g = td::pr_item("G");
    let mock = MultiHost::new();
    mock.dot_com.enqueue(Ok(fetched(vec![pr_a.clone()])));
    mock.ghes.enqueue(Ok(fetched(vec![pr_g.clone()])));
    let mut service = mock.service();

    let outcome = run(service.tick(&configs(), &hosts()));

    assert_eq!(
        outcome,
        TickOutcome::Updated(
            td::snapshot(vec![
                td::query_snapshot(com_query().id, vec![pr_a]),
                td::query_snapshot(ghes_query().id, vec![pr_g]),
            ]),
            vec![]
        )
    );
    assert_eq!(
        mock.dot_com.received(),
        vec![vec![com_query()]],
        "github.comには自ホストのクエリだけ渡す"
    );
    assert_eq!(
        mock.ghes.received(),
        vec![vec![ghes_query()]],
        "GHESには自ホストのクエリだけ渡す"
    );
}

#[test]
fn host_failure_is_isolated_to_its_queries() {
    let pr_a = td::pr_item("A");
    let pr_b = td::pr_item("B");
    let pr_g = td::pr_item("G");
    let mock = MultiHost::new();
    mock.dot_com.enqueue(Ok(fetched(vec![pr_a.clone()])));
    mock.dot_com
        .enqueue(Ok(fetched(vec![pr_a.clone(), pr_b.clone()])));
    mock.ghes.enqueue(Ok(fetched(vec![pr_g.clone()])));
    mock.ghes.enqueue(offline());
    let mut service = mock.service();

    run(service.tick(&configs(), &hosts()));
    let (snapshot, events) = updated(run(service.tick(&configs(), &hosts())));

    assert_eq!(
        snapshot.queries[0].items,
        vec![pr_a, pr_b.clone()],
        "無傷のホストは通常更新"
    );
    assert_eq!(
        snapshot.queries[1].items,
        vec![pr_g],
        "失敗ホストは前回値で補完"
    );
    assert_eq!(
        snapshot.queries[1].error.as_ref(),
        Some(&QueryError::Host {
            kind: HostErrorKind::Network,
            hostname: "ghes.example.com".to_owned()
        })
    );
    assert_eq!(
        events,
        vec![new_match(&com_query(), &pr_b)],
        "失敗ホストのクエリからはイベントを出さない"
    );
}

fn moved_query() -> QueryConfig {
    // Moves the query from dotCom to GHES with the same search expression
    QueryConfig {
        host_id: Some(ghes_host().id),
        ..com_query()
    }
}

#[test]
fn host_change_suppresses_events_for_one_tick() {
    let pr_x = td::pr_item("X");
    let pr_y = td::pr_item("Y");
    let pr_z = td::pr_item("Z");
    let moved = moved_query();
    let mock = MultiHost::new();
    mock.dot_com.enqueue(Ok(fetched(vec![pr_x])));
    mock.ghes.enqueue(Ok(vec![]));
    mock.dot_com.enqueue(Ok(vec![]));
    mock.dot_com.enqueue(Ok(vec![]));
    mock.ghes.enqueue(Ok(fetched(vec![pr_y.clone()])));
    mock.ghes
        .enqueue(Ok(fetched(vec![pr_y.clone(), pr_z.clone()])));
    let mut service = mock.service();

    run(service.tick(&[com_query()], &hosts()));
    let after_move = run(service.tick(std::slice::from_ref(&moved), &hosts()));
    let next_tick = run(service.tick(std::slice::from_ref(&moved), &hosts()));

    let (snapshot, events) = updated(after_move);
    assert_eq!(
        snapshot.queries[0].items,
        vec![pr_y],
        "変更直後も新ホストの取得結果は表示される"
    );
    assert_eq!(
        events,
        vec![],
        "ホスト変更直後のtickは通知しない(検索式変更と同じ扱い)"
    );

    let (_, next_events) = updated(next_tick);
    assert_eq!(
        next_events,
        vec![new_match(&moved, &pr_z)],
        "次のtickからは差分が出る"
    );
}

#[test]
fn host_change_does_not_show_old_host_items_while_new_host_fails() {
    let pr_x = td::pr_item("X");
    let moved = moved_query();
    let mock = MultiHost::new();
    mock.dot_com.enqueue(Ok(fetched(vec![pr_x])));
    mock.dot_com.enqueue(Ok(vec![]));
    mock.ghes.enqueue(Ok(vec![]));
    mock.ghes.enqueue(offline());
    let mut service = mock.service();

    run(service.tick(&[com_query()], &hosts()));
    let (snapshot, events) = updated(run(service.tick(&[moved], &hosts())));

    assert_eq!(
        snapshot.queries[0].items,
        vec![],
        "旧ホストのアイテムを新ホストの前回値として見せない"
    );
    assert_eq!(
        snapshot.queries[0].error.as_ref(),
        Some(&QueryError::Host {
            kind: HostErrorKind::Network,
            hostname: "ghes.example.com".to_owned()
        })
    );
    assert_eq!(events, vec![]);
}

#[test]
fn host_round_trip_through_failing_host_does_not_replay_events() {
    // Prevents a regression: going A (dotCom), then B (failing), then back to A would make the snapshot emptied
    // in the tick where B failed the diff base, and every item of A would count as a "new match"
    let pr_a = td::pr_item("A");
    let pr_b = td::pr_item("B");
    let moved = moved_query();
    let mock = MultiHost::new();
    // tick1: [prA, prB] from dotCom
    mock.dot_com
        .enqueue(Ok(fetched(vec![pr_a.clone(), pr_b.clone()])));
    mock.ghes.enqueue(Ok(vec![]));
    // tick2: switch to GHES, and GHES fails (the query shows as empty)
    mock.dot_com.enqueue(Ok(vec![]));
    mock.ghes.enqueue(offline());
    // tick3: switch back to dotCom. The same [prA, prB] is returned
    mock.dot_com
        .enqueue(Ok(fetched(vec![pr_a.clone(), pr_b.clone()])));
    mock.ghes.enqueue(Ok(vec![]));
    let mut service = mock.service();

    run(service.tick(&[com_query()], &hosts()));
    run(service.tick(&[moved], &hosts()));
    let back = run(service.tick(&[com_query()], &hosts()));

    let (snapshot, events) = updated(back);
    assert_eq!(snapshot.queries[0].items, vec![pr_a, pr_b]);
    assert_eq!(
        events,
        vec![],
        "元のホストに戻した直後のtickは通知しない(既存アイテムの再通知を防ぐ)"
    );
}

#[test]
fn rate_limited_host_is_skipped_until_reset_while_others_continue() {
    let t0 = at(1_780_000_000);
    let reset_at = t0 + Duration::seconds(100);
    let clock = MutableClock::new(t0);
    let pr_g = td::pr_item("G");
    let mock = MultiHost::new();
    mock.dot_com.enqueue_empty(3);
    mock.ghes.enqueue(rate_limited(reset_at));
    mock.ghes.enqueue(Ok(fetched(vec![pr_g.clone()])));
    let mut service = mock.service_with(Arc::new(NoTokenRefresh), clock.clock());

    let (first_snapshot, _) = updated(run(service.tick(&configs(), &hosts())));
    assert_eq!(
        first_snapshot.queries[1].error.as_ref(),
        Some(&QueryError::Host {
            kind: HostErrorKind::RateLimited,
            hostname: "ghes.example.com".to_owned()
        })
    );

    clock.advance_to(t0 + Duration::seconds(10));
    updated(run(service.tick(&configs(), &hosts())));
    assert_eq!(
        mock.ghes.call_count(),
        1,
        "reset前は該当ホストだけAPIを呼ばない"
    );
    assert_eq!(mock.dot_com.call_count(), 2, "他ホストはポーリング継続");

    clock.advance_to(t0 + Duration::seconds(200));
    let (snapshot, _) = updated(run(service.tick(&configs(), &hosts())));
    assert_eq!(snapshot.queries[1].items, vec![pr_g], "reset後は再取得する");
    assert_eq!(snapshot.queries[1].error, None);
}

#[test]
fn token_error_is_treated_as_host_auth_error() {
    let pr_a = td::pr_item("A");
    let mock = MultiHost::new();
    mock.dot_com.enqueue(Ok(fetched(vec![pr_a.clone()])));
    // GHES has not run gh auth login --hostname, so the token fetch fails with TokenError
    mock.ghes
        .enqueue(Err(GitHubClientError::Token(TokenError::NotLoggedIn(
            "no token".to_owned(),
        ))));
    let mut service = mock.service();

    let (snapshot, _) = updated(run(service.tick(&configs(), &hosts())));

    assert_eq!(
        snapshot.queries[1].error.as_ref(),
        Some(&QueryError::Host {
            kind: HostErrorKind::Auth,
            hostname: "ghes.example.com".to_owned()
        }),
        "トークン取得失敗は認証エラーとして表示する"
    );
    assert_eq!(snapshot.queries[0].items, vec![pr_a], "他ホストは無傷");
}

#[test]
fn all_hosts_auth_failed_returns_auth() {
    let mock = MultiHost::new();
    for _ in 0..2 {
        mock.dot_com.enqueue(unauthorized());
        mock.ghes.enqueue(unauthorized());
    }
    let mut service = mock.service();

    let outcome = run(service.tick(&configs(), &hosts()));

    assert_eq!(
        outcome,
        TickOutcome::Failed(TickError::Auth),
        "全ホストがauthのときだけポーリング停止につながるauthを返す"
    );
}

#[test]
fn mixed_auth_and_transient_failure_does_not_return_auth() {
    let mock = MultiHost::new();
    // dotCom has a temporary network outage, and GHES is logged out (a permanent auth failure)
    mock.dot_com.enqueue(offline());
    mock.ghes.enqueue(unauthorized());
    mock.ghes.enqueue(unauthorized());
    let mut service = mock.service();

    let outcome = run(service.tick(&configs(), &hosts()));

    assert_eq!(
        outcome,
        TickOutcome::Failed(TickError::Network),
        "一部ホストのauth失敗でポーリングを恒久停止しない(dotComは次のtickで回復し得る)"
    );
}

#[test]
fn all_hosts_rate_limited_returns_earliest_reset() {
    let t0 = at(1_780_000_000);
    let early_reset = t0 + Duration::seconds(60);
    let late_reset = t0 + Duration::seconds(600);
    let mock = MultiHost::new();
    mock.dot_com.enqueue(rate_limited(late_reset));
    mock.ghes.enqueue(rate_limited(early_reset));
    let mut service = mock.service_with(Arc::new(NoTokenRefresh), Box::new(move || t0));

    let outcome = run(service.tick(&configs(), &hosts()));

    assert_eq!(
        outcome,
        TickOutcome::Failed(TickError::RateLimited {
            until: Some(early_reset)
        }),
        "最も早いresetを返す(その時点でどれかのホストが再開できる)"
    );
}

#[test]
fn deferred_host_plus_fresh_failure_fails_tick_without_losing_baseline() {
    let t0 = at(1_780_000_000);
    let reset_at = t0 + Duration::seconds(100);
    let clock = MutableClock::new(t0);
    let pr_a = td::pr_item("A");
    let pr_b = td::pr_item("B");
    let mock = MultiHost::new();
    // tick1: dotCom returns [prA], and GHES is rate limited
    mock.dot_com.enqueue(Ok(fetched(vec![pr_a.clone()])));
    mock.ghes.enqueue(rate_limited(reset_at));
    // tick2 (GHES is skipped during its grace period): dotCom has a network outage, so the whole tick fails
    mock.dot_com.enqueue(offline());
    // tick3 (after the reset): both hosts recover. dotCom returns [prA, prB]
    mock.dot_com
        .enqueue(Ok(fetched(vec![pr_a.clone(), pr_b.clone()])));
    mock.ghes.enqueue(Ok(vec![]));
    let mut service = mock.service_with(Arc::new(NoTokenRefresh), clock.clock());

    run(service.tick(&[com_query()], &hosts()));
    clock.advance_to(t0 + Duration::seconds(10));
    let failed = run(service.tick(&[com_query()], &hosts()));
    clock.advance_to(t0 + Duration::seconds(200));
    let recovered = run(service.tick(&[com_query()], &hosts()));

    assert_eq!(
        failed,
        TickOutcome::Failed(TickError::RateLimited {
            until: Some(reset_at)
        }),
        "猶予中ホスト+新規失敗で取得ゼロならtick全体の失敗(auth以外を優先)"
    );
    let (snapshot, events) = updated(recovered);
    assert_eq!(snapshot.queries[0].items, vec![pr_a, pr_b.clone()]);
    assert_eq!(
        events,
        vec![new_match(&com_query(), &pr_b)],
        "復帰後は失敗前のスナップショットとの差分だけ通知する"
    );
}

#[test]
fn unauthorized_host_refreshes_token_with_its_hostname() {
    let pr_g = td::pr_item("G");
    let mock = MultiHost::new();
    mock.dot_com.enqueue(Ok(fetched(vec![])));
    mock.ghes.enqueue(unauthorized());
    mock.ghes.enqueue(Ok(fetched(vec![pr_g.clone()])));
    let refresher = Arc::new(RecordingRefresher::default());
    let mut service = mock.service_with(refresher.clone(), fixed_clock());

    let (snapshot, _) = updated(run(service.tick(&configs(), &hosts())));

    assert_eq!(
        snapshot.queries[1].items,
        vec![pr_g],
        "401はリフレッシュ後に1回リトライ"
    );
    assert_eq!(
        refresher.recorded(),
        vec!["ghes.example.com".to_owned()],
        "リフレッシュは該当ホストのhostnameで行う"
    );
}

// MARK: - Showing host outages (Task 40)

#[test]
fn host_failure_is_reported_as_host_issue() {
    let mock = MultiHost::new();
    mock.dot_com.enqueue(Ok(vec![]));
    mock.ghes.enqueue(offline());
    let mut service = mock.service();

    let (snapshot, _) = updated(run(service.tick(&[], &hosts())));

    assert_eq!(
        snapshot.host_issues,
        vec![HostIssue {
            host_id: ghes_host().id,
            hostname: "ghes.example.com".to_owned(),
            kind: HostErrorKind::Network,
        }],
        "失敗中のホストがスナップショットから分かる(サイドバー等の表示に使う。表示側がhostnameと合成する)"
    );
}

#[test]
fn rate_limit_deferral_is_also_reported_as_host_issue() {
    let t0 = at(1_780_000_000);
    let reset_at = t0 + Duration::seconds(100);
    let clock = MutableClock::new(t0);
    let mock = MultiHost::new();
    mock.dot_com.enqueue(Ok(vec![]));
    mock.dot_com.enqueue(Ok(vec![]));
    mock.ghes.enqueue(rate_limited(reset_at));
    let mut service = mock.service_with(Arc::new(NoTokenRefresh), clock.clock());

    run(service.tick(&[], &hosts()));
    clock.advance_to(t0 + Duration::seconds(10));
    let (snapshot, _) = updated(run(service.tick(&[], &hosts())));

    let kinds: Vec<HostErrorKind> = snapshot
        .host_issues
        .iter()
        .map(|issue| issue.kind)
        .collect();
    assert_eq!(
        kinds,
        vec![HostErrorKind::RateLimited],
        "API呼び出しをスキップしている間も障害として見える"
    );
}

#[test]
fn host_issues_are_empty_when_all_hosts_succeed() {
    let mock = MultiHost::new();
    mock.dot_com.enqueue(Ok(vec![]));
    mock.ghes.enqueue(Ok(vec![]));
    let mut service = mock.service();

    let (snapshot, _) = updated(run(service.tick(&[], &hosts())));

    assert_eq!(snapshot.host_issues, vec![]);
}

// MARK: - Multi-host notification integration (Task 36)

#[test]
fn next_tick_delay_uses_earliest_due_across_hosts() {
    let mock = MultiHost::new();
    mock.dot_com.enqueue(Ok(vec![]));
    mock.ghes.enqueue(Ok(vec![]));
    let mut service = mock.service();

    run(service.tick(&[], &hosts()));

    assert_eq!(
        service.next_tick_delay(),
        60.0,
        "次の期限はホストごとの間隔(dotCom=60 / ghes=max(60, server 300))の最小"
    );
}

// MARK: - Per-host scheduling (Phase 12)

fn t0() -> DateTime<Utc> {
    at(1_800_000_000)
}

fn tick_slow(service: &mut PollingService, configs: &[QueryConfig]) -> TickOutcome {
    run(service.tick(configs, &[GitHubHost::dot_com(), slow_ghes()]))
}

#[test]
fn per_host_interval_skips_hosts_before_their_due() {
    let clock = MutableClock::new(t0());
    let pr_g = td::pr_item("G");
    let mock = MultiHost::new();
    mock.dot_com.enqueue_empty(2);
    mock.ghes.enqueue(Ok(fetched(vec![pr_g.clone()])));
    let mut service = mock.service_with(Arc::new(NoTokenRefresh), clock.clock());

    tick_slow(&mut service, &configs());
    let delay = service.next_tick_delay();
    clock.advance_to(t0() + Duration::seconds(60));
    let second = tick_slow(&mut service, &configs());

    assert_eq!(delay, 60.0);
    let (snapshot, events) = updated(second);
    assert_eq!(
        snapshot.queries[1].items,
        vec![pr_g],
        "期限前のホストは前回値を保持する"
    );
    assert_eq!(snapshot.queries[1].error, None, "スキップはエラーではない");
    assert_eq!(snapshot.host_issues, vec![], "スキップは障害ではない");
    assert_eq!(events, vec![], "スキップからイベントは出ない");
    assert_eq!(mock.ghes.call_count(), 1, "期限前のホストはAPIを呼ばない");
    assert_eq!(mock.dot_com.call_count(), 2);
}

#[test]
fn skipped_host_resumes_with_correct_diff() {
    let clock = MutableClock::new(t0());
    let pr_g = td::pr_item("G");
    let pr_h = td::pr_item("H");
    let mock = MultiHost::new();
    mock.dot_com.enqueue_empty(3);
    mock.ghes.enqueue(Ok(fetched(vec![pr_g.clone()])));
    mock.ghes
        .enqueue(Ok(fetched(vec![pr_g.clone(), pr_h.clone()])));
    let mut service = mock.service_with(Arc::new(NoTokenRefresh), clock.clock());

    tick_slow(&mut service, &configs());
    service.next_tick_delay();
    clock.advance_to(t0() + Duration::seconds(60));
    tick_slow(&mut service, &configs());
    service.next_tick_delay();
    // Even if time advances past the plan (wake at t0+120, dotCom only) to the deadline, the host is fetched by the deadline rule
    clock.advance_to(t0() + Duration::seconds(300));
    let resumed = tick_slow(&mut service, &configs());

    let (snapshot, events) = updated(resumed);
    assert_eq!(snapshot.queries[1].items, vec![pr_g, pr_h.clone()]);
    assert_eq!(
        events,
        vec![new_match(&ghes_query(), &pr_h)],
        "スキップを挟んでもベースラインが保たれ、新規分だけがイベントになる"
    );
}

#[test]
fn due_host_failure_with_healthy_skipped_host_stays_updated() {
    let clock = MutableClock::new(t0());
    let pr_a = td::pr_item("A");
    let pr_g = td::pr_item("G");
    let mock = MultiHost::new();
    mock.dot_com.enqueue(Ok(fetched(vec![pr_a.clone()])));
    mock.dot_com.enqueue(offline());
    mock.ghes.enqueue(Ok(fetched(vec![pr_g.clone()])));
    let mut service = mock.service_with(Arc::new(NoTokenRefresh), clock.clock());

    tick_slow(&mut service, &configs());
    service.next_tick_delay();
    clock.advance_to(t0() + Duration::seconds(60));
    let second = tick_slow(&mut service, &configs());

    // A failure of only the hosts that are due does not fail the whole tick
    let (snapshot, events) = updated(second);
    assert_eq!(
        snapshot.queries[0].items,
        vec![pr_a],
        "失敗ホストは前回値で補完"
    );
    assert_eq!(
        snapshot.queries[0].error.as_ref(),
        Some(&QueryError::Host {
            kind: HostErrorKind::Network,
            hostname: "github.com".to_owned()
        })
    );
    assert_eq!(
        snapshot.queries[1].items,
        vec![pr_g],
        "スキップ中の健全ホストはそのまま"
    );
    assert_eq!(
        snapshot.host_issues,
        vec![HostIssue {
            host_id: GitHubHost::DOT_COM_ID,
            hostname: "github.com".to_owned(),
            kind: HostErrorKind::Network,
        }]
    );
    assert_eq!(events, vec![]);
}

#[test]
fn skipped_failing_host_keeps_issue_visible() {
    let clock = MutableClock::new(t0());
    let mock = MultiHost::new();
    mock.dot_com.enqueue_empty(2);
    mock.ghes.enqueue(offline());
    let mut service = mock.service_with(Arc::new(NoTokenRefresh), clock.clock());

    tick_slow(&mut service, &configs());
    service.next_tick_delay();
    clock.advance_to(t0() + Duration::seconds(60));
    let second = tick_slow(&mut service, &configs());

    let (snapshot, _) = updated(second);
    assert_eq!(
        snapshot.host_issues,
        vec![HostIssue {
            host_id: slow_ghes().id,
            hostname: "ghes.example.com".to_owned(),
            kind: HostErrorKind::Network,
        }],
        "期限待ちでスキップ中も直近の障害は見え続ける"
    );
    assert_eq!(
        snapshot.queries[1].error.as_ref(),
        Some(&QueryError::Host {
            kind: HostErrorKind::Network,
            hostname: "ghes.example.com".to_owned()
        })
    );
}

#[test]
fn invalidate_schedule_forces_all_hosts_next_tick() {
    let clock = MutableClock::new(t0());
    let mock = MultiHost::new();
    mock.dot_com.enqueue_empty(2);
    mock.ghes.enqueue_empty(2);
    let mut service = mock.service_with(Arc::new(NoTokenRefresh), clock.clock());

    tick_slow(&mut service, &configs());
    service.next_tick_delay();
    service.invalidate_schedule();
    clock.advance_to(t0() + Duration::seconds(1));
    tick_slow(&mut service, &configs());

    assert_eq!(
        mock.ghes.call_count(),
        2,
        "強制更新は期限前のホストも取得する"
    );
    assert_eq!(mock.dot_com.call_count(), 2);
}

#[test]
fn all_hosts_skipped_tick_keeps_previous_data() {
    let clock = MutableClock::new(t0());
    let pr_g = td::pr_item("G");
    let mock = MultiHost::new();
    mock.dot_com.enqueue(Ok(fetched(vec![])));
    mock.ghes.enqueue(Ok(fetched(vec![pr_g.clone()])));
    let mut service = mock.service_with(Arc::new(NoTokenRefresh), clock.clock());

    tick_slow(&mut service, &configs());
    service.next_tick_delay();
    clock.advance_to(t0() + Duration::seconds(60));
    // The planned host (dotCom) disappears from the host list and the rest are before their deadline, so every host is skipped
    let outcome = run(service.tick(&[ghes_query()], &[slow_ghes()]));

    // Skipping every host is not a failure
    let (snapshot, events) = updated(outcome);
    assert_eq!(
        snapshot.queries,
        vec![td::query_snapshot(ghes_query().id, vec![pr_g])]
    );
    assert_eq!(events, vec![]);
}

#[test]
fn query_with_unknown_host_shows_error_without_breaking_others() {
    let orphan = QueryConfig {
        host_id: Some(HostId::from_u128(0xCCCC_CCCC_0000_4000_8000_0000_0000_0001)),
        ..td::query_with(0x30, "消えたホスト", ChannelConfig::MUTED_CHANNEL_ID)
    };
    let pr_a = td::pr_item("A");
    let mock = MultiHost::new();
    mock.dot_com.enqueue(Ok(fetched(vec![pr_a.clone()])));
    let mut service = mock.service();

    let outcome = run(service.tick(&[com_query(), orphan], &dot_com_only()));

    let (snapshot, _) = updated(outcome);
    assert_eq!(snapshot.queries[0].items, vec![pr_a]);
    assert_eq!(snapshot.queries[1].items, vec![]);
    assert_eq!(
        snapshot.queries[1].error.as_ref(),
        Some(&QueryError::HostNotFound)
    );
}

// MARK: - Hardening state management

#[test]
fn removed_hosts_state_is_dropped() {
    let mock = MultiHost::new();
    mock.dot_com.enqueue_empty(2);
    mock.ghes.enqueue(Ok(vec![]));
    let mut service = mock.service();

    run(service.tick(&[], &hosts()));
    let second = run(service.tick(&[], &dot_com_only()));

    let (snapshot, events) = updated(second);
    assert_eq!(
        snapshot.host_issues,
        vec![],
        "削除したホストは障害としても残らない"
    );
    assert_eq!(events, vec![]);
    let delay = service.next_tick_delay();
    assert!(
        (delay - 60.0).abs() <= 1.0,
        "期限計算が削除したホストに引きずられない: {delay}"
    );
}

#[test]
fn mismatched_query_result_count_falls_back_to_previous_items() {
    let c1 = td::query_with(0x40, "A", ChannelConfig::MUTED_CHANNEL_ID);
    let c2 = td::query_with(0x50, "B", ChannelConfig::MUTED_CHANNEL_ID);
    let pr_a = td::pr_item("A");
    let pr_b = td::pr_item("B");
    let pr_c = td::pr_item("C");
    let mock = MultiHost::new();
    let result = |item: &WorkItem| QueryFetchResult {
        items: Some(vec![item.clone()]),
        error_message: None,
    };
    mock.dot_com.enqueue(Ok(vec![result(&pr_a), result(&pr_b)]));
    // The second tick returns a contract violation (1 result for 2 queries)
    mock.dot_com.enqueue(Ok(vec![result(&pr_c)]));
    let mut service = mock.service();

    run(service.tick(&[c1.clone(), c2.clone()], &dot_com_only()));
    let second = run(service.tick(&[c1, c2], &dot_com_only()));

    let (snapshot, events) = updated(second);
    assert_eq!(
        snapshot.queries[0].items,
        vec![pr_a],
        "件数不一致は誤帰属せず前回値で補完"
    );
    assert_eq!(snapshot.queries[1].items, vec![pr_b]);
    assert_eq!(events, vec![]);
}

#[test]
fn client_is_created_once_per_host_across_ticks() {
    let dot_com = MockClient::new();
    let ghes = MockClient::new();
    for _ in 0..2 {
        dot_com.enqueue(Ok(vec![]));
        ghes.enqueue(Ok(vec![]));
    }
    let created = Arc::new(Mutex::new(0_usize));
    let ghes_id = ghes_host().id;
    let counter = Arc::clone(&created);
    let mut service = PollingService::new(
        Box::new(move |host| {
            *counter.lock().unwrap() += 1;
            if host.id == ghes_id {
                ghes.clone()
            } else {
                dot_com.clone()
            }
        }),
        Arc::new(NoTokenRefresh),
        fixed_clock(),
    );

    run(service.tick(&[], &hosts()));
    run(service.tick(&[], &hosts()));

    assert_eq!(
        *created.lock().unwrap(),
        2,
        "クライアントはホストごとに1回だけ生成してキャッシュする"
    );
}

#[test]
fn host_issues_are_sorted_by_hostname() {
    let host_b = GitHubHost::new(
        HostId::from_u128(0xDDDD_DDDD_0000_4000_8000_0000_0000_0001),
        "b.example.com",
    );
    let host_a = GitHubHost::new(
        HostId::from_u128(0xEEEE_EEEE_0000_4000_8000_0000_0000_0001),
        "a.example.com",
    );
    let dot_com = MockClient::new();
    let client_a = MockClient::new();
    let client_b = MockClient::new();
    dot_com.enqueue(Ok(vec![]));
    client_a.enqueue(offline());
    client_b.enqueue(offline());
    let (id_a, id_b) = (host_a.id, host_b.id);
    let mut service = PollingService::new(
        Box::new(move |host| {
            if host.id == id_a {
                client_a.clone()
            } else if host.id == id_b {
                client_b.clone()
            } else {
                dot_com.clone()
            }
        }),
        Arc::new(NoTokenRefresh),
        fixed_clock(),
    );

    let outcome = run(service.tick(&[], &[GitHubHost::dot_com(), host_b, host_a]));

    let (snapshot, _) = updated(outcome);
    let hostnames: Vec<&str> = snapshot
        .host_issues
        .iter()
        .map(|issue| issue.hostname.as_str())
        .collect();
    assert_eq!(
        hostnames,
        vec!["a.example.com", "b.example.com"],
        "hostIssuesはhostname順(辞書順の揺れでUIが動かないように)"
    );
}

#[test]
fn explicit_dot_com_host_id_behaves_like_nil() {
    let explicit = QueryConfig {
        host_id: Some(GitHubHost::DOT_COM_ID),
        ..td::query_with(0x60, "明示的dotCom", ChannelConfig::MUTED_CHANNEL_ID)
    };
    let mock = MultiHost::new();
    mock.dot_com.enqueue(Ok(vec![
        QueryFetchResult {
            items: Some(vec![]),
            error_message: None,
        },
        QueryFetchResult {
            items: Some(vec![]),
            error_message: None,
        },
    ]));
    mock.ghes.enqueue(Ok(vec![]));
    let mut service = mock.service();

    run(service.tick(&[com_query(), explicit.clone()], &hosts()));

    assert_eq!(
        mock.dot_com.received(),
        vec![vec![com_query(), explicit]],
        "hostID未設定と明示的なdotCom指定は同じバッチになる"
    );
}

#[test]
fn refresh_token_failure_after401_is_host_auth_error() {
    let pr_a = td::pr_item("A");
    let mock = MultiHost::new();
    mock.dot_com.enqueue(Ok(fetched(vec![pr_a.clone()])));
    mock.ghes.enqueue(unauthorized());
    let refresher = Arc::new(RecordingRefresher {
        failure: Some(GitHubClientError::Token(TokenError::NotLoggedIn(
            "no token".to_owned(),
        ))),
        ..RecordingRefresher::default()
    });
    let mut service = mock.service_with(refresher, fixed_clock());

    let (snapshot, _) = updated(run(service.tick(&configs(), &hosts())));

    assert_eq!(
        snapshot.queries[1].error.as_ref(),
        Some(&QueryError::Host {
            kind: HostErrorKind::Auth,
            hostname: "ghes.example.com".to_owned()
        }),
        "リフレッシュ自体の失敗も該当ホストの認証エラーに閉じる"
    );
    assert_eq!(snapshot.queries[0].items, vec![pr_a], "他ホストは無傷");
    assert_eq!(
        mock.ghes.call_count(),
        1,
        "リフレッシュ失敗後はリトライしない"
    );
}

#[test]
fn empty_host_list_shows_query_errors_without_crashing() {
    let mock = MultiHost::new();
    let mut service = mock.service();

    let outcome = run(service.tick(&[com_query()], &[]));

    let (snapshot, events) = updated(outcome);
    assert_eq!(snapshot.queries[0].items, vec![]);
    assert_eq!(
        snapshot.queries[0].error.as_ref(),
        Some(&QueryError::HostNotFound)
    );
    assert_eq!(events, vec![]);
}

// MARK: - Quirks of the Swift app (behavior kept in the port)

#[test]
fn rate_limit_without_reset_time_does_not_defer_the_host() {
    // A rate limit with a nil resetAt has no postponement deadline, so the next tick fetches again
    let mock = MultiHost::new();
    mock.dot_com
        .enqueue(Err(GitHubClientError::RateLimited { reset_at: None }));
    mock.dot_com.enqueue(Ok(fetched(vec![])));
    let mut service = mock.service();

    let first = run(service.tick(&[com_query()], &dot_com_only()));
    let second = run(service.tick(&[com_query()], &dot_com_only()));

    assert_eq!(
        first,
        TickOutcome::Failed(TickError::RateLimited { until: None })
    );
    assert_eq!(mock.dot_com.call_count(), 2);
    updated(second);
}

#[test]
fn http_graphql_and_transport_errors_are_network_errors() {
    for error in [
        GitHubClientError::Http { status: 502 },
        GitHubClientError::GraphQl(vec!["boom".to_owned()]),
        GitHubClientError::Transport("x".to_owned()),
    ] {
        let client = MockClient::new();
        client.enqueue(Err(error));
        let mut service = single_service(&client);

        assert_eq!(
            tick_single(&mut service, &[sec()]),
            TickOutcome::Failed(TickError::Network)
        );
    }
}

#[test]
fn next_tick_delay_is_sixty_before_any_tick() {
    let mock = MultiHost::new();
    let mut service = mock.service();

    assert_eq!(service.next_tick_delay(), 60.0);
}

#[test]
fn duplicate_host_ids_use_the_first_host() {
    let mock = MultiHost::new();
    mock.dot_com.enqueue(Ok(vec![]));
    let duplicate = GitHubHost {
        hostname: "other.example.com".to_owned(),
        ..GitHubHost::dot_com()
    };
    let mut service = mock.service();

    updated(run(service.tick(&[], &[GitHubHost::dot_com(), duplicate])));

    assert_eq!(mock.dot_com.call_count(), 1);
}

#[test]
fn deferred_host_is_not_fetched_again_before_its_reset() {
    // Does not fetch until the deadline (the reset time) has passed. Fetches once it has passed
    let t0 = at(1_780_000_000);
    let reset_at = t0 + Duration::seconds(100);
    let clock = MutableClock::new(t0);
    let client = MockClient::new();
    client.enqueue(rate_limited(reset_at));
    client.enqueue(Ok(fetched(vec![])));
    let mut service =
        PollingService::single_host(client.clone(), Arc::new(NoTokenRefresh), clock.clock());

    tick_single(&mut service, &[sec()]);
    clock.advance_to(reset_at - Duration::nanoseconds(1));
    tick_single(&mut service, &[sec()]);
    assert_eq!(client.call_count(), 1);
    clock.advance_to(reset_at);
    tick_single(&mut service, &[sec()]);
    assert_eq!(client.call_count(), 2);
}

#[test]
fn next_tick_delay_waits_for_the_later_of_due_and_reset() {
    let t0 = at(1_780_000_000);
    let clock = MutableClock::new(t0);
    let client = MockClient::new();
    client.enqueue(rate_limited(t0 + Duration::seconds(300)));
    let mut service =
        PollingService::single_host(client.clone(), Arc::new(NoTokenRefresh), clock.clock());

    tick_single(&mut service, &[sec()]);

    assert_eq!(
        service.next_tick_delay(),
        300.0,
        "間隔(60秒)よりresetが遅い場合はresetまで待つ"
    );
}

proptest! {
    /// The wait is "the remaining interval", with a lower bound of 1 second
    #[test]
    fn next_tick_delay_is_the_remaining_interval_with_a_floor(
        interval in 1_u32..10_000,
        elapsed in 0_u32..20_000,
    ) {
        let clock = MutableClock::new(t0());
        let client = MockClient::new();
        client.enqueue(Ok(fetched(vec![])));
        let host = GitHubHost { poll_interval: f64::from(interval), ..GitHubHost::dot_com() };
        let mut service =
            PollingService::single_host(client, Arc::new(NoTokenRefresh), clock.clock());
        run(service.tick(&[sec()], std::slice::from_ref(&host)));
        clock.advance_to(t0() + Duration::seconds(i64::from(elapsed)));

        let delay = service.next_tick_delay();

        let expected = (f64::from(interval) - f64::from(elapsed)).max(1.0);
        prop_assert!((delay - expected).abs() < 1e-6, "{delay} != {expected}");
    }

    /// The list of failed hosts is in hostname order for any combination of hostnames
    #[test]
    fn host_issues_are_always_sorted_by_hostname(names in proptest::collection::btree_set("[a-z]{1,6}\\.example\\.com", 1..5)) {
        // Only github.com succeeds (when every host fails, the whole tick fails)
        let mut host_list = vec![GitHubHost::dot_com()];
        host_list.extend(names.iter().enumerate().rev().map(|(index, name)| {
            GitHubHost::new(HostId::from_u128(0x1000 + index as u128), name.clone())
        }));
        let mut service = PollingService::new(
            Box::new(|host| {
                let client = MockClient::new();
                if host.id == GitHubHost::DOT_COM_ID {
                    client.enqueue(Ok(vec![]));
                } else {
                    client.enqueue(offline());
                }
                client
            }),
            Arc::new(NoTokenRefresh),
            fixed_clock(),
        );

        let (snapshot, _) = updated(run(service.tick(&[], &host_list)));

        let hostnames: Vec<&String> = snapshot.host_issues.iter().map(|issue| &issue.hostname).collect();
        let mut sorted = hostnames.clone();
        sorted.sort();
        prop_assert_eq!(hostnames, sorted);
        prop_assert_eq!(snapshot.host_issues.len(), host_list.len() - 1);
    }
}

#[test]
fn offset_adds_seconds_and_saturates_at_the_ends_of_time() {
    assert_eq!(
        offset(at(100), 1.5),
        at(100) + Duration::milliseconds(1_500)
    );
    assert_eq!(offset(at(100), -60.0), at(40));
    assert_eq!(
        offset(DateTime::<Utc>::MAX_UTC, 1.0),
        DateTime::<Utc>::MAX_UTC
    );
    assert_eq!(
        offset(DateTime::<Utc>::MIN_UTC, -1.0),
        DateTime::<Utc>::MIN_UTC
    );
    // Extreme numbers of seconds are clamped to the limit, so they do not overflow and keep their direction
    assert!(offset(at(0), 1e300) > at(0));
    assert!(offset(at(0), -1e300) < at(0));
    assert_eq!(offset(at(0), f64::NAN), at(0));
}

#[test]
fn seconds_between_handles_spans_beyond_nanosecond_range() {
    assert_eq!(seconds_between(at(160), at(100)), 60.0);
    assert_eq!(seconds_between(at(100), at(160)), -60.0);
    // Beyond 292 years the value no longer fits in nanoseconds, so it is computed in milliseconds
    let thousand_years = 1_000.0 * 365.0 * 86_400.0;
    let later = at(thousand_years as i64);
    assert!((seconds_between(later, at(0)) - thousand_years).abs() < 1.0);
}
