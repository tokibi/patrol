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

    /// URLに安全に埋め込めるホスト名だけを許す(小文字英数字・ドット・ハイフン、任意で :ポート)。
    /// userinfo(@)やパス区切り等が紛れ込むと、URLパーサの解釈次第で意図しないホストへ
    /// リクエストが向かい得るため、UI層だけでなくモデル層でも弾く
    public static func isValidHostname(_ hostname: String) -> Bool {
        let parts = hostname.split(separator: ":", omittingEmptySubsequences: false)
        guard parts.count <= 2, let host = parts.first else { return false }
        guard !host.isEmpty,
              host.allSatisfy({ "abcdefghijklmnopqrstuvwxyz0123456789.-".contains($0) }),
              host.first != "-", host.first != ".",
              host.last != "-", host.last != "." else { return false }
        if parts.count == 2 {
            guard let port = Int(parts[1]), (1...65535).contains(port) else { return false }
        }
        return true
    }

    /// エンドポイントURLはホスト名から規約で導出する(個別入力はさせない)。
    /// 不正なホスト名は必ず失敗する予約ドメイン(RFC 2606)に落とす
    /// (文字列補間+強制アンラップでクラッシュさせない。通常は保存前の検証で弾かれている)
    public var endpoint: GitHubEndpoint {
        if hostname == "github.com" {
            return .dotCom
        }
        guard Self.isValidHostname(hostname),
              let graphQLURL = Self.url(hostname: hostname, path: "/api/graphql"),
              let restBaseURL = Self.url(hostname: hostname, path: "/api/v3") else {
            return GitHubEndpoint(
                graphQLURL: URL(string: "https://invalid.invalid/api/graphql")!,
                restBaseURL: URL(string: "https://invalid.invalid/api/v3")!
            )
        }
        return GitHubEndpoint(graphQLURL: graphQLURL, restBaseURL: restBaseURL)
    }

    private static func url(hostname: String, path: String) -> URL? {
        var components = URLComponents()
        components.scheme = "https"
        let parts = hostname.split(separator: ":")
        components.host = parts.first.map(String.init)
        if parts.count == 2 {
            components.port = Int(parts[1])
        }
        components.path = path
        return components.url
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
    /// 不正なホスト名と重複ホスト名(dotComとの重複含む)は読み込み時に落とす
    /// (破損・旧データへの防御。同一ホストの二重ポーリングと通知の重複を防ぐ)
    public func load() -> [GitHubHost] {
        guard let data = defaults.data(forKey: Self.key),
              let hosts = try? JSONDecoder().decode([GitHubHost].self, from: data) else {
            return [.dotCom]
        }
        var seenHostnames: Set<String> = [GitHubHost.dotCom.hostname]
        let extras = hosts.filter { host in
            host.id != GitHubHost.dotCom.id
                && GitHubHost.isValidHostname(host.hostname)
                && seenHostnames.insert(host.hostname).inserted
        }
        return [.dotCom] + extras
    }

    public func save(_ hosts: [GitHubHost]) {
        guard let data = try? JSONEncoder().encode(hosts) else { return }
        defaults.set(data, forKey: Self.key)
    }
}
