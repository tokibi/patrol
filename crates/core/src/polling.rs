//! ポーリング: 取得 → 前回値補完 → 差分検出 → スナップショット更新(Swift版の `Polling/`)。

pub mod service;
pub mod snapshot_diff;
pub mod snapshot_store;

pub use service::{
    ClientFactory, Clock, NoTokenRefresh, PollingService, TickError, TickOutcome, TokenRefresher,
};
pub use snapshot_diff::{events, Event};
pub use snapshot_store::SnapshotStore;
