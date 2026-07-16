import Foundation

/// セクション編集のフォームモードの背後のモデル。
/// 保存形式はあくまでクエリ文字列で、フォームはそれを生成/解析するUIの道具。
/// フォームで表現できないクエリは `init(parsing:)` がnilを返し、UIは詳細モードで開く。
public struct SectionQueryForm: Equatable, Sendable {
    public enum Kind: String, CaseIterable, Sendable {
        case pullRequest
        case issue
    }

    public enum Involvement: String, CaseIterable, Sendable {
        case reviewRequested
        case authored
        case assigned
        case mentioned
    }

    public var kind: Kind
    /// nil = 対象指定なし(例: リポジトリ全体のPRを見るセクション)
    public var involvement: Involvement?
    public var includeLabels: [String]
    public var excludeLabels: [String]
    /// 空 = 指定なし。"owner/name"(repo:になる)または "org:name"(そのまま)
    public var repo: String

    public init(
        kind: Kind = .pullRequest,
        involvement: Involvement? = .reviewRequested,
        includeLabels: [String] = [],
        excludeLabels: [String] = [],
        repo: String = ""
    ) {
        self.kind = kind
        self.involvement = involvement
        self.includeLabels = includeLabels
        self.excludeLabels = excludeLabels
        self.repo = repo
    }

    public func buildQuery() -> String {
        var parts = ["is:open", kind == .pullRequest ? "is:pr" : "is:issue"]
        if let involvement {
            parts.append(involvement.qualifier)
        }
        parts += includeLabels.map { "label:\($0)" }
        parts += excludeLabels.map { "-label:\($0)" }
        if !repo.isEmpty {
            parts.append(repo.hasPrefix("org:") ? repo : "repo:\(repo)")
        }
        return parts.joined(separator: " ")
    }

    public init?(parsing query: String) {
        guard !query.contains("\"") else { return nil }

        var isOpen = false
        var kind: Kind?
        var involvement: Involvement?
        var includeLabels: [String] = []
        var excludeLabels: [String] = []
        var repo = ""

        for token in query.split(separator: " ").map(String.init) {
            switch token {
            case "is:open":
                isOpen = true
            case "is:pr":
                guard kind == nil else { return nil }
                kind = .pullRequest
            case "is:issue":
                guard kind == nil else { return nil }
                kind = .issue
            case _ where Involvement.allCases.contains(where: { $0.qualifier == token }):
                guard involvement == nil else { return nil }
                involvement = Involvement.allCases.first { $0.qualifier == token }
            case _ where token.hasPrefix("label:"):
                includeLabels.append(String(token.dropFirst("label:".count)))
            case _ where token.hasPrefix("-label:"):
                excludeLabels.append(String(token.dropFirst("-label:".count)))
            case _ where token.hasPrefix("repo:"):
                guard repo.isEmpty else { return nil }
                repo = String(token.dropFirst("repo:".count))
            case _ where token.hasPrefix("org:"):
                guard repo.isEmpty else { return nil }
                repo = token
            default:
                return nil
            }
        }

        guard isOpen, let kind else { return nil }
        self.init(
            kind: kind,
            involvement: involvement,
            includeLabels: includeLabels,
            excludeLabels: excludeLabels,
            repo: repo
        )
    }
}

private extension SectionQueryForm.Involvement {
    var qualifier: String {
        switch self {
        case .reviewRequested: "review-requested:@me"
        case .authored: "author:@me"
        case .assigned: "assignee:@me"
        case .mentioned: "mentions:@me"
        }
    }
}
