import Foundation

/// 名前付きAPIホスト。セクションはこれを参照してGitHub.com/GHESを使い分ける。
public struct GitHubHost: Equatable, Identifiable, Sendable, Codable {
    public var id: UUID
    /// スキーム・パスなしのホスト名(例: "github.com" / "ghes.example.com")
    public var hostname: String

    public init(id: UUID, hostname: String) {
        self.id = id
        self.hostname = hostname
    }

    /// エンドポイントURLはホスト名から規約で導出する(個別入力はさせない)。
    public var endpoint: GitHubEndpoint {
        if hostname == "github.com" {
            return .dotCom
        }
        return GitHubEndpoint(
            graphQLURL: URL(string: "https://\(hostname)/api/graphql")!,
            restBaseURL: URL(string: "https://\(hostname)/api/v3")!
        )
    }

    /// idを固定し、`SectionConfig.hostID == nil` の解決先として常に同一になるようにする。
    public static let dotCom = GitHubHost(
        id: UUID(uuidString: "9DA9DE28-0001-4000-8000-000000000001")!,
        hostname: "github.com"
    )
}

/// ホスト一覧のUserDefaults永続化。
@MainActor
public final class HostStore {
    private static let key = "hosts.v1"
    private let defaults: UserDefaults

    public init(defaults: UserDefaults = .standard) {
        self.defaults = defaults
    }

    /// 常にdotComを先頭に含める(未保存なら[dotCom]のみ)。
    public func load() -> [GitHubHost] {
        guard let data = defaults.data(forKey: Self.key),
              let hosts = try? JSONDecoder().decode([GitHubHost].self, from: data) else {
            return [.dotCom]
        }
        return [.dotCom] + hosts.filter { $0.id != GitHubHost.dotCom.id }
    }

    public func save(_ hosts: [GitHubHost]) {
        guard let data = try? JSONEncoder().encode(hosts) else { return }
        defaults.set(data, forKey: Self.key)
    }
}
