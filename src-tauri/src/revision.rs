//! 状態の版番号。`ipc::publish` はIPCのスレッドとトレイ、ポーリングのループから並行して呼ばれ、
//! 状態の切り出しと、UI・メニューバー・パネルへの反映の間に別のスレッドが入りうる。
//! 古い状態が新しい状態の後に届いて画面を戻さないよう、切り出した状態に版番号を付け、
//! 反映する側が、すでに反映した版より古いものを捨てる。
//! 公開の処理全体を1つのロックで囲うと、メインスレッドの完了を待つ呼び出しと組み合わさってデッドロックするため、ロックは使わない。
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;

use patrol_core::{Core, MenuBarState, ViewState};

/// ある時点のコアの状態。`revision` は、状態を変更した順に増える
pub struct Snapshot {
    pub revision: u64,
    pub view: ViewState,
    pub menu_bar: MenuBarState,
}

/// 版番号の採番器。アプリで1つだけ持つ
#[derive(Default)]
pub struct Revisions(AtomicU64);

impl Revisions {
    /// コアの状態を切り出し、版番号を付ける。採番はコアのロックを持ったまま行う。
    /// 状態を変える処理もそのロックの中で行うので、番号の順が状態の変更の順になる。
    /// 戻った後の反映(トレイ・ウィンドウ・イベント)はロックの外で行う
    #[expect(
        clippy::disallowed_methods,
        reason = "This is where the state shown on screen is cut out with a revision. Only this function may call `Core::view`"
    )]
    pub fn snapshot(&self, core: &Mutex<Core>) -> Snapshot {
        let core = core.lock().unwrap();
        let revision = self.0.fetch_add(1, Ordering::SeqCst) + 1;
        Snapshot {
            revision,
            view: core.view(),
            menu_bar: core.menu_bar(),
        }
    }
}

/// 反映する側が持つ、最後に反映した版。反映する処理を実行するスレッドの上で `admit` を呼ぶと、
/// 反映の順がそのスレッドで決まる
#[derive(Default)]
pub struct LatestRevision(AtomicU64);

impl LatestRevision {
    /// `revision` がこれまでに受け入れた版より新しければ記録して真を返す。同じか古ければ偽を返し、反映してはならない
    pub fn admit(&self, revision: u64) -> bool {
        self.0.fetch_max(revision, Ordering::SeqCst) < revision
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use chrono::{TimeZone, Utc};
    use patrol_core::ids::SequentialIdGenerator;
    use patrol_core::kv_store::MemoryStore;
    use patrol_core::layout::PaneHandle;
    use patrol_core::{Action, Core};

    use super::*;

    fn core() -> Mutex<Core> {
        Mutex::new(Core::new(
            Arc::new(MemoryStore::new()),
            Box::new(|| Utc.timestamp_opt(1_000, 0).unwrap()),
            Box::new(SequentialIdGenerator::new()),
            patrol_core::locale::Locale::Ja,
            crate::copy::initial_names,
        ))
    }

    /// 反映する側。ラベルや幅のように、最後に反映した状態だけが残る
    struct Sink {
        latest: LatestRevision,
        shown: Mutex<Option<f64>>,
    }

    impl Sink {
        fn new() -> Self {
            Self {
                latest: LatestRevision::default(),
                shown: Mutex::new(None),
            }
        }

        fn apply(&self, snapshot: &Snapshot) {
            if self.latest.admit(snapshot.revision) {
                *self.shown.lock().unwrap() = Some(snapshot.view.layout.sidebar_width);
            }
        }
    }

    #[test]
    fn revisions_follow_the_order_of_the_state_changes() {
        let (core, revisions) = (core(), Revisions::default());

        let first = revisions.snapshot(&core);
        core.lock().unwrap().dispatch(Action::EndPaneDrag);
        let second = revisions.snapshot(&core);

        assert_eq!(first.revision, 1);
        assert_eq!(second.revision, 2);
    }

    #[test]
    fn a_snapshot_delivered_late_does_not_replace_a_newer_one() {
        let (core, revisions, sink) = (core(), Revisions::default(), Sink::new());
        // 公開Aが状態を切り出した後、状態が変わり、公開Bがそれを切り出す
        let a = revisions.snapshot(&core);
        core.lock().unwrap().dispatch(Action::DragPane {
            handle: PaneHandle::SidebarFeed,
            dx: 40.0,
        });
        let b = revisions.snapshot(&core);
        assert_ne!(a.view.layout.sidebar_width, b.view.layout.sidebar_width);

        // BがAより先に反映された
        sink.apply(&b);
        sink.apply(&a);

        assert_eq!(
            *sink.shown.lock().unwrap(),
            Some(b.view.layout.sidebar_width)
        );
    }

    #[test]
    fn a_snapshot_delivered_in_order_is_applied() {
        let (core, revisions, sink) = (core(), Revisions::default(), Sink::new());
        let a = revisions.snapshot(&core);
        let b = revisions.snapshot(&core);

        sink.apply(&a);
        sink.apply(&b);

        assert_eq!(sink.latest.0.load(Ordering::SeqCst), b.revision);
    }

    #[test]
    fn the_same_revision_is_not_applied_twice() {
        let latest = LatestRevision::default();
        assert!(latest.admit(3));
        assert!(!latest.admit(3));
        assert!(!latest.admit(2));
        assert!(latest.admit(4));
    }
}
