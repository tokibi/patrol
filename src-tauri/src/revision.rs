//! State revisions. `ipc::publish` is called concurrently from the IPC thread, the tray and the polling loop,
//! so another thread can come in between taking the state and applying it to the UI, the menu bar and the panel.
//! So that an old state that arrives after a new one does not turn the display back, each state taken gets a revision number,
//! and the side that applies it drops anything older than the revision it already applied.
//! It uses no lock: one lock around the whole publish would deadlock when combined with a call that waits for the main thread to finish.
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;

use patrol_core::{Core, MenuBarState, ViewState};

/// The core's state at one point in time. `revision` increases in the order the state changed
pub struct Snapshot {
    pub revision: u64,
    pub view: ViewState,
    pub menu_bar: MenuBarState,
}

/// The counter that assigns revision numbers. The app has only one
#[derive(Default)]
pub struct Revisions(AtomicU64);

impl Revisions {
    /// Takes the core's state and attaches a revision number. The numbering happens while holding the core's lock.
    /// The code that changes the state also runs inside that lock, so the order of the numbers is the order of the state changes.
    /// The application after it returns (tray, window, event) happens outside the lock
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

/// The last revision applied, held by the side that applies. When `admit` is called on the thread that runs the application,
/// that thread decides the order of the applications
#[derive(Default)]
pub struct LatestRevision(AtomicU64);

impl LatestRevision {
    /// If `revision` is newer than any revision accepted so far, it records it and returns true. If it is the same or older, it returns false, and the caller must not apply it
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

    /// The side that applies. Like the label or the width, only the state applied last remains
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
        // After publish A takes the state, the state changes, and publish B takes it
        let a = revisions.snapshot(&core);
        core.lock().unwrap().dispatch(Action::DragPane {
            handle: PaneHandle::SidebarFeed,
            dx: 40.0,
        });
        let b = revisions.snapshot(&core);
        assert_ne!(a.view.layout.sidebar_width, b.view.layout.sidebar_width);

        // B was applied before A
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
