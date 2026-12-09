import Foundation

/// 前回tickで取得したSnapshotをUserDefaultsに永続化する。起動直後の空表示を防ぐための
/// キャッシュであり、差分検出の基準ではない(PollingServiceのメモリ内previousSnapshotとは独立)。
/// 目的は「即時表示」のみのため、ダウンタイム中の変化を再起動時のイベントとして発火させないよう
/// PollingServiceには渡さない(空の状態から開始し、初回tickでstate.snapshotが正規値に置き換わる)。
/// エンコードの失敗は無視する(次のtickで再保存される)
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
