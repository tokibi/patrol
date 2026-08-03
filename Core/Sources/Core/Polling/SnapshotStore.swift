import Foundation

/// 前回tickで取得したSnapshotをUserDefaultsに永続化する。起動直後の空表示を潰すための
/// キャッシュで、差分検出の基準ではない(PollingServiceのメモリ内previousSnapshotとは独立)。
/// 目的が「即時表示」だけなので、ダウンタイム中の変化を再起動時のイベントとして焚かないよう
/// PollingServiceには渡さない(空きから開始→初回tickでstate.snapshotが正規値に置き換わる)。
/// エンコード失敗は握り潰す(次tickで再保存される)
@MainActor
public final class SnapshotStore {
    private static let key = "snapshot.v1"
    private let defaults: UserDefaults

    public init(defaults: UserDefaults = .standard) {
        self.defaults = defaults
    }

    public func load() -> Snapshot? {
        guard let data = defaults.data(forKey: Self.key) else { return nil }
        return try? JSONDecoder().decode(Snapshot.self, from: data)
    }

    public func save(_ snapshot: Snapshot) {
        guard let data = try? JSONEncoder().encode(snapshot) else { return }
        defaults.set(data, forKey: Self.key)
    }

    public func clear() {
        defaults.removeObject(forKey: Self.key)
    }
}
