import Foundation

public struct GitHubEndpoint: Sendable {
    public let graphQLURL: URL
    public let restBaseURL: URL

    public init(graphQLURL: URL, restBaseURL: URL) {
        self.graphQLURL = graphQLURL
        self.restBaseURL = restBaseURL
    }

    public static let dotCom = GitHubEndpoint(
        graphQLURL: URL(string: "https://api.github.com/graphql")!,
        restBaseURL: URL(string: "https://api.github.com")!
    )
}

public enum GitHubClientError: Error, Equatable {
    case unauthorized
    case rateLimited(resetAt: Date?)
    case http(status: Int)
    /// dataがnullでerrorsのみ返ったとき(メッセージ一覧)
    case graphQL([String])
    /// サーバー提供のURLが自ホスト外を指していた(トークン付きリクエストを送らない)
    case untrustedURL(URL)
}

public struct SectionFetchResult: Equatable, Sendable {
    /// nil = このセクションの取得失敗(呼び出し側が前回値で補完する)
    public let items: [WorkItem]?
    public let errorMessage: String?

    public init(items: [WorkItem]?, errorMessage: String?) {
        self.items = items
        self.errorMessage = errorMessage
    }
}

public struct GitHubClient: Sendable {
    let endpoint: GitHubEndpoint
    let session: URLSession
    let token: @Sendable () async throws -> String

    public init(
        endpoint: GitHubEndpoint = .dotCom,
        session: URLSession = .shared,
        token: @escaping @Sendable () async throws -> String
    ) {
        self.endpoint = endpoint
        self.session = session
        self.token = token
    }

    // MARK: - Public API

    public func viewerLogin() async throws -> String {
        let data = try await postGraphQL(query: "query { viewer { login } }")
        let envelope = try Self.decoder.decode(GraphQLEnvelope<ViewerData>.self, from: data)
        guard let viewer = envelope.data?.viewer else {
            throw GitHubClientError.graphQL(envelope.errorMessages)
        }
        return viewer.login
    }

    /// ユーザー定義セクションをエイリアス s0..sN + variables で1クエリに束ねて取得する。
    /// GraphQL部分エラーは path のエイリアス名で該当セクションに対応付ける。
    public func fetchSections(_ configs: [SectionConfig]) async throws -> [SectionFetchResult] {
        guard !configs.isEmpty else { return [] }

        let indices = 0..<configs.count
        let varDefs = indices.map { "$q\($0): String!" }.joined(separator: ", ")
        let fields = indices.map { i in
            "  s\(i): search(query: $q\(i), type: ISSUE, first: 30) { nodes { __typename ...prFields ...issueFields } }"
        }.joined(separator: "\n")
        let query = """
        query(\(varDefs)) {
        \(fields)
        }
        fragment prFields on PullRequest {
          id title url number updatedAt isDraft
          repository { nameWithOwner }
          labels(first: 10) { nodes { name color } }
          reviewDecision
          reviewRequests(first: 10) { nodes { requestedReviewer {
            ... on User { login avatarUrl }
            ... on Team { name }
          } } }
          latestOpinionatedReviews(first: 10) { nodes { state author { login avatarUrl } } }
          commits(last: 1) { nodes { commit { statusCheckRollup { state } } } }
        }
        fragment issueFields on Issue {
          id title url number updatedAt
          repository { nameWithOwner }
          labels(first: 10) { nodes { name color } }
        }
        """
        let variables = Dictionary(uniqueKeysWithValues: configs.enumerated().map { ("q\($0.offset)", $0.element.query) })

        let data = try await postGraphQL(query: query, variables: variables)
        let envelope = try Self.decoder.decode(GraphQLEnvelope<[String: SearchResult?]>.self, from: data)
        guard let sections = envelope.data else {
            throw GitHubClientError.graphQL(envelope.errorMessages)
        }

        return indices.map { i in
            let alias = "s\(i)"
            if let result = sections[alias], let result {
                return SectionFetchResult(items: result.workItems, errorMessage: nil)
            }
            let message = envelope.errors?.first { $0.path?.first == alias }?.message
                ?? envelope.errorMessages.first
            return SectionFetchResult(items: nil, errorMessage: message)
        }
    }

    // MARK: - Shared plumbing(Notifications.swiftからも使う)

    static let decoder: JSONDecoder = {
        let decoder = JSONDecoder()
        decoder.dateDecodingStrategy = .iso8601
        return decoder
    }()

    /// 2xx/304は通し、それ以外は `GitHubClientError` に変換する
    /// (既読化APIは205/202を返すため2xx全般を成功とみなす)。
    static func checkStatus(_ response: URLResponse) throws {
        guard let http = response as? HTTPURLResponse else { return }
        switch http.statusCode {
        case 200..<300, 304:
            return
        case 401:
            throw GitHubClientError.unauthorized
        case 403, 429:
            let resetAt = http.value(forHTTPHeaderField: "X-RateLimit-Reset")
                .flatMap(Double.init)
                .map(Date.init(timeIntervalSince1970:))
            throw GitHubClientError.rateLimited(resetAt: resetAt)
        case let status:
            throw GitHubClientError.http(status: status)
        }
    }

    func authorizedRequest(url: URL) async throws -> URLRequest {
        var request = URLRequest(url: url)
        request.setValue("Bearer \(try await token())", forHTTPHeaderField: "Authorization")
        return request
    }

    // MARK: - GraphQL

    private func postGraphQL(query: String, variables: [String: String]? = nil) async throws -> Data {
        struct Body: Encodable {
            let query: String
            let variables: [String: String]?
        }
        var request = try await authorizedRequest(url: endpoint.graphQLURL)
        request.httpMethod = "POST"
        request.setValue("application/json", forHTTPHeaderField: "Content-Type")
        request.httpBody = try JSONEncoder().encode(Body(query: query, variables: variables))
        let (data, response) = try await session.data(for: request)
        try Self.checkStatus(response)
        return data
    }

}

// MARK: - GraphQL response decoding

struct GraphQLEnvelope<D: Decodable>: Decodable {
    let data: D?
    let errors: [GraphQLError]?

    var errorMessages: [String] { (errors ?? []).map(\.message) }

    struct GraphQLError: Decodable {
        let message: String
        /// エラー箇所(先頭はクエリのエイリアス名)。文字列以外の要素(配列インデックス等)はnil
        let path: [String?]?

        private enum CodingKeys: String, CodingKey {
            case message, path
        }

        init(from decoder: any Decoder) throws {
            let container = try decoder.container(keyedBy: CodingKeys.self)
            message = try container.decode(String.self, forKey: .message)
            path = try container.decodeIfPresent([LenientString].self, forKey: .path)?.map(\.value)
        }

        private struct LenientString: Decodable {
            let value: String?
            init(from decoder: any Decoder) throws {
                value = try? decoder.singleValueContainer().decode(String.self)
            }
        }
    }
}

private struct ViewerData: Decodable {
    let viewer: Viewer
    struct Viewer: Decodable {
        let login: String
    }
}

/// PRとissueのフィールドを全てoptionalで持つ共用ノード。
/// インラインフラグメント不一致の `{}` は必須フィールド欠落として除外する。
private struct SearchResult: Decodable {
    let nodes: [Node]?

    /// __typename でPR/issueを判別する(Discussion等の未対応タイプは除外)
    var workItems: [WorkItem] {
        (nodes ?? []).compactMap { node in
            switch node.typename {
            case "PullRequest": node.pullRequest.map(WorkItem.pullRequest)
            case "Issue": node.issue.map(WorkItem.issue)
            default: nil
            }
        }
    }

    struct Node: Decodable {
        let typename: String?
        let id: String?
        let title: String?
        let url: URL?
        let number: Int?
        let updatedAt: Date?
        let isDraft: Bool?
        let repository: Repository?
        let reviewDecision: String?
        let labels: Labels?
        let reviewRequests: ReviewRequests?
        let latestOpinionatedReviews: Reviews?
        let commits: Commits?

        private enum CodingKeys: String, CodingKey {
            case typename = "__typename"
            case id, title, url, number, updatedAt, isDraft, repository, reviewDecision
            case labels, reviewRequests, latestOpinionatedReviews, commits
        }

        struct Repository: Decodable { let nameWithOwner: String }
        struct Labels: Decodable { let nodes: [LabelNode]? }
        struct LabelNode: Decodable {
            let name: String?
            let color: String?
        }
        struct Commits: Decodable { let nodes: [CommitNode]? }
        struct CommitNode: Decodable { let commit: Commit? }
        struct Commit: Decodable { let statusCheckRollup: Rollup? }
        struct Rollup: Decodable { let state: String? }
        struct ReviewRequests: Decodable { let nodes: [ReviewRequestNode]? }
        struct ReviewRequestNode: Decodable { let requestedReviewer: RequestedReviewer? }
        struct RequestedReviewer: Decodable {
            let login: String?   // User
            let name: String?    // Team
            let avatarUrl: URL?
        }
        struct Reviews: Decodable { let nodes: [ReviewNode]? }
        struct ReviewNode: Decodable {
            let state: String?
            let author: Author?
        }
        struct Author: Decodable {
            let login: String?
            let avatarUrl: URL?
        }

        var labelTags: [LabelTag] {
            (labels?.nodes ?? []).compactMap { node in
                guard let name = node.name, let color = node.color else { return nil }
                return LabelTag(name: name, colorHex: color)
            }
        }

        /// レビュー済み(再依頼中を除く)→ 依頼中 の順に統合する。
        /// 再依頼された人は reviewRequests に現れるため「依頼中」を優先する。
        var mergedReviewers: [PullRequest.Reviewer] {
            let requested: [PullRequest.Reviewer] = (reviewRequests?.nodes ?? []).compactMap { node in
                guard let reviewer = node.requestedReviewer,
                      let login = reviewer.login ?? reviewer.name else { return nil }
                return PullRequest.Reviewer(login: login, avatarURL: reviewer.avatarUrl, state: .requested)
            }
            let requestedLogins = Set(requested.map(\.login))

            let reviewed: [PullRequest.Reviewer] = (latestOpinionatedReviews?.nodes ?? []).compactMap { node in
                guard let author = node.author, let login = author.login,
                      !requestedLogins.contains(login) else { return nil }
                let state: PullRequest.Reviewer.State = switch node.state {
                case "APPROVED": .approved
                case "CHANGES_REQUESTED": .changesRequested
                default: .commented
                }
                return PullRequest.Reviewer(login: login, avatarURL: author.avatarUrl, state: state)
            }
            return reviewed + requested
        }

        var pullRequest: PullRequest? {
            guard let id, let title, let url, let number, let updatedAt,
                  let repository else { return nil }
            let rollupState = commits?.nodes?.first?.commit?.statusCheckRollup?.state
            return PullRequest(
                id: id,
                title: title,
                url: url,
                repository: repository.nameWithOwner,
                number: number,
                updatedAt: updatedAt,
                isDraft: isDraft ?? false,
                ciState: rollupState.flatMap(PullRequest.CIState.init(rawValue:)) ?? .none,
                reviewDecision: reviewDecision.flatMap(PullRequest.ReviewDecision.init(rawValue:)) ?? .none,
                reviewers: mergedReviewers,
                labels: labelTags
            )
        }

        var issue: Issue? {
            guard let id, let title, let url, let number, let updatedAt,
                  let repository else { return nil }
            return Issue(
                id: id,
                title: title,
                url: url,
                repository: repository.nameWithOwner,
                number: number,
                updatedAt: updatedAt,
                labels: labelTags
            )
        }
    }
}
