//! ポーリングのループ。コアの tick の手順(`begin_tick` → `PollingService::tick` → `finish_tick`)を
//! ロックの外で回し、結果をUIとメニューバーと通知へ流す。
//! `Core` のロックは `begin_tick` と `finish_tick` の間だけ外す(tick中のネットワーク待ちで IPC を止めない)。
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::Duration;

use crate::copy;
use patrol_core::locale::Locale;
use patrol_core::notifier::NotificationContent;
use patrol_core::polling::{PollingService, TickOutcome};
use patrol_core::Core;
use tauri::{AppHandle, Manager};
use tokio::sync::Notify;

use crate::notification::NotificationPresenter;
use crate::{ipc, CoreState};

/// 「今すぐ同期」の要求。ループの待機を中断して、次の tick で全ホストを取得し直させる。
/// `PollingService` はループだけが持つため、`invalidate_schedule` はループが起きた直後に呼ぶ。
/// 要求を印とセットで残すので、tick の最中に届いた要求も次の周回で取りこぼさない
#[derive(Default)]
pub struct Refresher {
    requested: AtomicBool,
    wake: Notify,
}

impl Refresher {
    pub fn request(&self) {
        self.requested.store(true, Ordering::SeqCst);
        self.wake.notify_one();
    }

    fn take_request(&self) -> bool {
        self.requested.swap(false, Ordering::SeqCst)
    }
}

/// 1回の tick の結果。配信とログはループが行う
#[derive(Debug, PartialEq)]
pub struct TickReport {
    pub notifications: Vec<NotificationContent>,
    /// 通知の件名の言語。`finish_tick` と同じロックの中で読む
    pub locale: Locale,
    /// Swift版の `print("polled: ...")` / `print("tick failed: ...")` と同じ内容
    pub log: String,
}

/// 1回分の tick。`core` のロックは tick の間は持たない
pub async fn tick_once(core: &Mutex<Core>, service: &mut PollingService) -> TickReport {
    let input = core.lock().unwrap().begin_tick();
    let outcome = service.tick(&input.configs, &input.hosts).await;
    let log = describe(&outcome);
    let (notifications, locale) = {
        let mut core = core.lock().unwrap();
        (core.finish_tick(outcome), core.locale())
    };
    TickReport {
        notifications,
        locale,
        log,
    }
}

fn describe(outcome: &TickOutcome) -> String {
    match outcome {
        TickOutcome::Updated(snapshot, events) => {
            let counts: Vec<String> = snapshot
                .queries
                .iter()
                .map(|query| query.items.len().to_string())
                .collect();
            format!(
                "polled: queries=[{}] events={}",
                counts.join("/"),
                events.len()
            )
        }
        TickOutcome::Failed(error) => format!("tick failed: {error:?}"),
    }
}

/// ポーリングを回し続ける。tick のたびに状態を流し、通知を出し、`next_tick_delay` だけ待つ
pub async fn run(app: AppHandle, mut service: PollingService, presenter: NotificationPresenter) {
    loop {
        let refresher = app.state::<Refresher>();
        if refresher.take_request() {
            service.invalidate_schedule();
        }
        let report = tick_once(&app.state::<CoreState>().0, &mut service).await;
        eprintln!("[patrol] {}", report.log);
        if let Err(error) = ipc::publish(&app) {
            eprintln!("[patrol] 状態を流せない: {error}");
        }
        for content in &report.notifications {
            let title = copy::notification_title(report.locale, &content.title);
            eprintln!("[patrol] notification: [{title}] {}", content.body);
            presenter.present(content, report.locale).await;
        }
        let delay = Duration::from_secs_f64(service.next_tick_delay());
        tokio::select! {
            () = tokio::time::sleep(delay) => {}
            () = refresher.wake.notified() => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::AtomicUsize;
    use std::sync::Arc;

    use async_trait::async_trait;
    use chrono::{TimeZone, Utc};
    use patrol_core::github::{GitHubClientError, GitHubFetching, QueryFetchResult};
    use patrol_core::ids::SequentialIdGenerator;
    use patrol_core::kv_store::MemoryStore;
    use patrol_core::models::{Issue, WorkItem};
    use patrol_core::polling::NoTokenRefresh;
    use patrol_core::queries::QueryConfig;

    use super::*;

    /// 呼び出しごとに、全クエリへ返すアイテムの数を増やす取得先。1回目は0件、2回目は1件
    struct GrowingFetcher {
        calls: AtomicUsize,
    }

    #[async_trait]
    impl GitHubFetching for GrowingFetcher {
        async fn viewer_login(&self) -> Result<String, GitHubClientError> {
            Ok("me".to_owned())
        }

        async fn fetch_queries(
            &self,
            configs: &[QueryConfig],
        ) -> Result<Vec<QueryFetchResult>, GitHubClientError> {
            let call = self.calls.fetch_add(1, Ordering::SeqCst);
            Ok(configs
                .iter()
                .map(|_| QueryFetchResult {
                    items: Some(
                        (0..call)
                            .map(|n| {
                                WorkItem::Issue(Box::new(Issue {
                                    id: format!("I_{n}"),
                                    title: "title".to_owned(),
                                    url: url::Url::parse("https://example.com/1").unwrap(),
                                    repository: "owner/repo".to_owned(),
                                    number: 1,
                                    updated_at: Utc.timestamp_opt(0, 0).unwrap(),
                                    labels: Vec::new(),
                                    latest_comment: None,
                                }))
                            })
                            .collect(),
                    ),
                    error_message: None,
                })
                .collect())
        }
    }

    fn fixture() -> (Mutex<Core>, PollingService) {
        let core = Core::new(
            Arc::new(MemoryStore::new()),
            Box::new(|| Utc.timestamp_opt(1_000, 0).unwrap()),
            Box::new(SequentialIdGenerator::new()),
            Locale::Ja,
            crate::copy::initial_names,
        );
        let service = PollingService::single_host(
            Arc::new(GrowingFetcher {
                calls: AtomicUsize::new(0),
            }),
            Arc::new(NoTokenRefresh),
            Box::new(|| Utc.timestamp_opt(1_000, 0).unwrap()),
        );
        (Mutex::new(core), service)
    }

    #[tokio::test]
    #[expect(
        clippy::disallowed_methods,
        reason = "The test reads the core's state directly. It is not shown on screen"
    )]
    async fn the_first_tick_updates_the_core_and_logs_the_counts_without_notifying() {
        let (core, mut service) = fixture();

        let report = tick_once(&core, &mut service).await;

        assert_eq!(report.log, "polled: queries=[0/0/0] events=0");
        assert!(report.notifications.is_empty());
        assert!(core.lock().unwrap().view().last_updated.is_some());
    }

    #[tokio::test]
    #[expect(
        clippy::disallowed_methods,
        reason = "The test reads the core's state directly. It is not shown on screen"
    )]
    async fn a_new_match_comes_back_as_the_notification_that_finish_tick_returned() {
        let (core, mut service) = fixture();
        tick_once(&core, &mut service).await;

        let report = tick_once(&core, &mut service).await;

        // 既定のチャンネルに属するクエリ(レビュー依頼)の新着だけが通知になる
        assert_eq!(report.log, "polled: queries=[1/1/1] events=3");
        assert_eq!(report.notifications.len(), 1, "{:?}", report.notifications);
        assert!(report.notifications[0].body.contains("owner/repo"));
        let view = core.lock().unwrap().view();
        assert_eq!(view.sidebar.groups[0].queries[0].count, 1);
    }

    #[tokio::test]
    async fn a_refresh_request_is_kept_until_the_loop_takes_it_and_wakes_the_sleep() {
        let refresher = Refresher::default();
        assert!(!refresher.take_request());

        refresher.request();

        // 待機の前に届いた要求でも、待機はすぐに終わる
        tokio::time::timeout(Duration::from_secs(1), refresher.wake.notified())
            .await
            .expect("要求で起きる");
        assert!(refresher.take_request());
        assert!(!refresher.take_request(), "1回の要求は1回だけ処理する");
    }
}
