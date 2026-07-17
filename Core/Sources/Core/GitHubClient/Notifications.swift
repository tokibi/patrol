import Foundation

public enum NotificationsResult: Equatable, Sendable {
    case notModified(pollInterval: Int?)
    case updated(items: [NotificationItem], lastModified: String?, pollInterval: Int?)
}

/// 通知の詳細表示に使う最新コメントの抜粋。
public struct CommentExcerpt: Equatable, Sendable {
    public let author: String
    public let body: String
    /// コメントアンカー付きのWeb URL(例: `.../pull/12#issuecomment-999`)
    public let htmlURL: URL?

    public init(author: String, body: String, htmlURL: URL? = nil) {
        self.author = author
        self.body = body
        self.htmlURL = htmlURL
    }
}

extension GitHubClient {
    /// コメントAPI(`latest_comment_url`)から投稿者と本文を取得する。
    /// issue/PR本体のURLが渡された場合もbody/user構造は同じ。
    public func fetchComment(url: URL) async throws -> CommentExcerpt {
        // latest_comment_urlはサーバー提供値。トークン付きリクエストは自ホストのHTTPSにしか送らない
        // (侵害されたホストが任意のURLへ自ホストのトークンを流出させるのを防ぐ)
        guard url.scheme == "https",
              url.host()?.lowercased() == endpoint.restBaseURL.host()?.lowercased(),
              url.port == endpoint.restBaseURL.port else {
            throw GitHubClientError.untrustedURL(url)
        }
        let request = try await authorizedRequest(url: url)
        var withAccept = request
        withAccept.setValue("application/vnd.github+json", forHTTPHeaderField: "Accept")
        let (data, response) = try await session.data(for: withAccept)
        try Self.checkStatus(response)
        let comment = try Self.restDecoder.decode(CommentBody.self, from: data)
        return CommentExcerpt(
            author: comment.user?.login ?? "",
            body: comment.body?.trimmingCharacters(in: .whitespacesAndNewlines) ?? "",
            htmlURL: comment.htmlUrl
        )
    }

    private struct CommentBody: Decodable {
        let body: String?
        let htmlUrl: URL?
        let user: User?
        struct User: Decodable { let login: String }
    }

    /// `GET /notifications`(未読のみ)。`ifModifiedSince` を渡すと条件付きリクエストになり、
    /// 変化がなければ304(レート制限を消費しない)。
    public func fetchNotifications(ifModifiedSince: String?) async throws -> NotificationsResult {
        var request = try await authorizedRequest(url: endpoint.restBaseURL.appending(path: "notifications"))
        request.setValue("application/vnd.github+json", forHTTPHeaderField: "Accept")
        if let ifModifiedSince {
            request.setValue(ifModifiedSince, forHTTPHeaderField: "If-Modified-Since")
        }

        let (data, response) = try await session.data(for: request)
        try Self.checkStatus(response)

        let http = response as? HTTPURLResponse
        let pollInterval = http?.value(forHTTPHeaderField: "X-Poll-Interval").flatMap(Int.init)

        if http?.statusCode == 304 {
            return .notModified(pollInterval: pollInterval)
        }

        let threads = try Self.restDecoder.decode([NotificationThread].self, from: data)
        return .updated(
            items: threads.map(\.item),
            lastModified: http?.value(forHTTPHeaderField: "Last-Modified"),
            pollInterval: pollInterval
        )
    }

    /// 通知スレッド1件を既読にする(`PATCH /notifications/threads/{id}`)。
    public func markNotificationRead(threadID: String) async throws {
        var request = try await authorizedRequest(
            url: endpoint.restBaseURL.appending(path: "notifications/threads/\(threadID)")
        )
        request.httpMethod = "PATCH"
        request.setValue("application/vnd.github+json", forHTTPHeaderField: "Accept")
        let (_, response) = try await session.data(for: request)
        try Self.checkStatus(response)
    }

    /// 全通知を既読にする(`PUT /notifications`)。
    public func markAllNotificationsRead() async throws {
        var request = try await authorizedRequest(url: endpoint.restBaseURL.appending(path: "notifications"))
        request.httpMethod = "PUT"
        request.setValue("application/vnd.github+json", forHTTPHeaderField: "Accept")
        request.setValue("application/json", forHTTPHeaderField: "Content-Type")
        request.httpBody = Data("{}".utf8)
        let (_, response) = try await session.data(for: request)
        try Self.checkStatus(response)
    }

    static let restDecoder: JSONDecoder = {
        let decoder = JSONDecoder()
        decoder.keyDecodingStrategy = .convertFromSnakeCase
        decoder.dateDecodingStrategy = .iso8601
        return decoder
    }()
}

private struct NotificationThread: Decodable {
    let id: String
    let reason: String
    let updatedAt: Date
    let subject: Subject
    let repository: Repository

    struct Subject: Decodable {
        let title: String
        let url: URL?
        let latestCommentUrl: URL?
        let type: String
    }

    struct Repository: Decodable {
        let fullName: String
        let htmlUrl: URL
    }

    var item: NotificationItem {
        NotificationItem(
            threadID: id,
            title: subject.title,
            repository: repository.fullName,
            reason: reason,
            updatedAt: updatedAt,
            webURL: webURL,
            latestCommentURL: subject.latestCommentUrl
        )
    }

    /// subject.url(API URL、例 `.../repos/o/r/pulls/12`)の末尾数値とtypeからブラウザURLを組み立てる。
    /// 導出できない場合はリポジトリトップにフォールバック。
    private var webURL: URL? {
        guard let apiURL = subject.url,
              Int(apiURL.lastPathComponent) != nil else {
            return repository.htmlUrl
        }
        let number = apiURL.lastPathComponent
        switch subject.type {
        case "PullRequest":
            return repository.htmlUrl.appending(path: "pull/\(number)")
        case "Issue":
            return repository.htmlUrl.appending(path: "issues/\(number)")
        default:
            return repository.htmlUrl
        }
    }
}
