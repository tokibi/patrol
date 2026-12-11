//! Polling: fetch, fill in from the previous values, detect diffs, update the snapshot (the Swift app's `Polling/`).

pub mod service;
pub mod snapshot_diff;
pub mod snapshot_store;

pub use service::{
    ClientFactory, Clock, NoTokenRefresh, PollingService, TickError, TickOutcome, TokenRefresher,
};
pub use snapshot_diff::{events, Event};
pub use snapshot_store::SnapshotStore;
