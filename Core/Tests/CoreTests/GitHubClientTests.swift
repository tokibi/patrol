import Foundation
import XCTest
import Core

/// HTTP層を差し替えるURLProtocolスタブ。テストは直列実行なのでstatic handlerで足りる。
final class StubURLProtocol: URLProtocol {
    nonisolated(unsafe) static var handler: (@Sendable (URLRequest) throws -> (HTTPURLResponse, Data))?

    override class func canInit(with request: URLRequest) -> Bool { true }
    override class func canonicalRequest(for request: URLRequest) -> URLRequest { request }

    override func startLoading() {
        guard let handler = Self.handler else {
            fatalError("StubURLProtocol.handler not set")
        }
        do {
            let (response, data) = try handler(request)
            client?.urlProtocol(self, didReceive: response, cacheStoragePolicy: .notAllowed)
            client?.urlProtocol(self, didLoad: data)
            client?.urlProtocolDidFinishLoading(self)
        } catch {
            client?.urlProtocol(self, didFailWithError: error)
        }
    }

    override func stopLoading() {}
}

func makeStubbedSession() -> URLSession {
    let configuration = URLSessionConfiguration.ephemeral
    configuration.protocolClasses = [StubURLProtocol.self]
    return URLSession(configuration: configuration)
}

func makeClient(token: String = "test-token") -> GitHubClient {
    GitHubClient(session: makeStubbedSession(), token: { token })
}

func makeHTTPResponse(status: Int, headers: [String: String] = [:]) -> HTTPURLResponse {
    HTTPURLResponse(
        url: URL(string: "https://api.github.com/graphql")!,
        statusCode: status,
        httpVersion: nil,
        headerFields: headers
    )!
}

/// URLProtocolではhttpBodyがnilになるため、httpBodyStreamから読み出す
func requestBody(_ request: URLRequest) -> Data {
    if let body = request.httpBody { return body }
    guard let stream = request.httpBodyStream else { return Data() }
    stream.open()
    defer { stream.close() }
    var data = Data()
    var buffer = [UInt8](repeating: 0, count: 4096)
    while stream.hasBytesAvailable {
        let count = stream.read(&buffer, maxLength: buffer.count)
        guard count > 0 else { break }
        data.append(buffer, count: count)
    }
    return data
}

final class FetchSectionsTests: XCTestCase {
    override func tearDown() {
        StubURLProtocol.handler = nil
        super.tearDown()
    }

    private let configs = [
        TestData.section(
            id: UUID(uuidString: "00000000-0000-0000-0000-000000000001")!,
            name: "A",
            query: "is:open is:pr review-requested:@me label:need_review"
        ),
        TestData.section(
            id: UUID(uuidString: "00000000-0000-0000-0000-000000000002")!,
            name: "B",
            query: "is:open is:issue assignee:@me"
        ),
    ]

    func testDecodesMultipleSectionsFromOneRequest() async throws {
        let body = #"""
        {"data": {
          "s0": {"nodes": [{
            "__typename": "PullRequest",
            "id": "PR_1", "title": "Fix bug", "url": "https://github.com/o/r/pull/12",
            "number": 12, "updatedAt": "2026-07-01T12:00:00Z", "isDraft": false,
            "repository": {"nameWithOwner": "o/r"},
            "reviewDecision": null,
            "labels": {"nodes": [
              {"name": "need_review", "color": "d73a4a"},
              {"name": "backend", "color": "0e8a16"}
            ]},
            "reviewRequests": {"nodes": [
              {"requestedReviewer": {"login": "carol", "avatarUrl": "https://avatars.example.com/carol"}},
              {"requestedReviewer": {"login": "bob", "avatarUrl": "https://avatars.example.com/bob"}}
            ]},
            "latestOpinionatedReviews": {"nodes": [
              {"state": "APPROVED", "author": {"login": "alice", "avatarUrl": "https://avatars.example.com/alice"}},
              {"state": "CHANGES_REQUESTED", "author": {"login": "bob", "avatarUrl": "https://avatars.example.com/bob"}}
            ]},
            "commits": {"nodes": [{"commit": {"statusCheckRollup": {"state": "SUCCESS"}}}]}
          }]},
          "s1": {"nodes": [{
            "__typename": "Issue",
            "id": "I_1", "title": "Broken", "url": "https://github.com/o/r/issues/34",
            "number": 34, "updatedAt": "2026-07-03T12:00:00Z",
            "labels": {"nodes": [{"name": "bug", "color": "d73a4a"}]},
            "repository": {"nameWithOwner": "o/r"}
          }]}
        }}
        """#
        nonisolated(unsafe) var capturedBody = Data()
        StubURLProtocol.handler = { request in
            capturedBody = requestBody(request)
            return (makeHTTPResponse(status: 200), Data(body.utf8))
        }

        let results = try await makeClient().fetchSections(configs)

        XCTAssertEqual(results.count, 2)
        XCTAssertEqual(results[0].items?.count, 1)
        XCTAssertEqual(results[0].items?.first?.id, "PR_1")
        XCTAssertEqual(results[0].items?.first?.pullRequest?.ciState, .success)
        XCTAssertEqual(
            results[0].items?.first?.pullRequest?.reviewers,
            [
                // レビュー済み(再依頼されていない人)が先、待ちが後。再依頼(bob)は待ち扱い
                PullRequest.Reviewer(login: "alice", avatarURL: URL(string: "https://avatars.example.com/alice"), state: .approved),
                PullRequest.Reviewer(login: "carol", avatarURL: URL(string: "https://avatars.example.com/carol"), state: .requested),
                PullRequest.Reviewer(login: "bob", avatarURL: URL(string: "https://avatars.example.com/bob"), state: .requested),
            ]
        )
        XCTAssertEqual(
            results[0].items?.first?.pullRequest?.labels,
            [
                LabelTag(name: "need_review", colorHex: "d73a4a"),
                LabelTag(name: "backend", colorHex: "0e8a16"),
            ]
        )
        XCTAssertEqual(results[1].items?.count, 1)
        XCTAssertEqual(results[1].items?.first?.id, "I_1")
        XCTAssertNil(results[1].items?.first?.pullRequest)
        guard case let .issue(issue)? = results[1].items?.first else {
            XCTFail("expected issue")
            return
        }
        XCTAssertEqual(issue.labels, [LabelTag(name: "bug", colorHex: "d73a4a")])

        let sent = try JSONSerialization.jsonObject(with: capturedBody) as? [String: Any]
        let variables = sent?["variables"] as? [String: String]
        XCTAssertEqual(variables?["q0"], "is:open is:pr review-requested:@me label:need_review")
        XCTAssertEqual(variables?["q1"], "is:open is:issue assignee:@me")
        let query = sent?["query"] as? String
        XCTAssertTrue(query?.contains("$q0: String!") == true)
        XCTAssertTrue(query?.contains("s1: search(query: $q1") == true)
    }

    func testDecodesLatestCommentStreams() async throws {
        let body = #"""
        {"data": {
          "s0": {"nodes": [{
            "__typename": "PullRequest",
            "id": "PR_9", "title": "T", "url": "https://github.com/o/r/pull/9",
            "number": 9, "updatedAt": "2026-07-01T12:00:00Z", "isDraft": false,
            "repository": {"nameWithOwner": "o/r"},
            "comments": {"nodes": [{
              "id": "IC_1", "author": {"login": "alice"}, "bodyText": "  nice work  ",
              "url": "https://github.com/o/r/pull/9#issuecomment-1",
              "viewerDidAuthor": false, "createdAt": "2026-07-02T10:00:00Z"
            }]},
            "reviews": {"nodes": [{
              "id": "PRR_1", "state": "COMMENTED", "bodyText": "",
              "url": "https://github.com/o/r/pull/9#pullrequestreview-1",
              "viewerDidAuthor": false, "createdAt": "2026-07-02T11:00:00Z",
              "author": {"login": "bob"},
              "comments": {"nodes": [{
                "bodyText": "inline reply",
                "url": "https://github.com/o/r/pull/9#discussion_r1",
                "author": {"login": "bob"}
              }]}
            }]}
          }]},
          "s1": {"nodes": [{
            "__typename": "Issue",
            "id": "I_1", "title": "B", "url": "https://github.com/o/r/issues/34",
            "number": 34, "updatedAt": "2026-07-03T12:00:00Z",
            "repository": {"nameWithOwner": "o/r"},
            "comments": {"nodes": [{
              "id": "IC_2", "author": {"login": "dave"}, "bodyText": "me too",
              "url": "https://github.com/o/r/issues/34#issuecomment-2",
              "viewerDidAuthor": true, "createdAt": "2026-07-03T13:00:00Z"
            }]}
          }]}
        }}
        """#
        nonisolated(unsafe) var capturedBody = Data()
        StubURLProtocol.handler = { request in
            capturedBody = requestBody(request)
            return (makeHTTPResponse(status: 200), Data(body.utf8))
        }

        let results = try await makeClient().fetchSections(configs)

        let iso = ISO8601DateFormatter()
        let pr = results[0].items?.first?.pullRequest
        XCTAssertEqual(pr?.latestComment, LatestComment(
            id: "IC_1", author: "alice", excerpt: "nice work",
            url: URL(string: "https://github.com/o/r/pull/9#issuecomment-1"),
            isMine: false, createdAt: iso.date(from: "2026-07-02T10:00:00Z")!
        ), "会話コメント。抜粋は前後の空白を落とす")
        XCTAssertEqual(pr?.latestCommentedReview, LatestComment(
            id: "PRR_1", author: "bob", excerpt: "inline reply",
            url: URL(string: "https://github.com/o/r/pull/9#discussion_r1"),
            isMine: false, createdAt: iso.date(from: "2026-07-02T11:00:00Z")!
        ), "本文が空の暗黙レビューは内包コメントから抜粋・URLを取る")

        guard case let .issue(issue)? = results[1].items?.first else {
            XCTFail("expected issue")
            return
        }
        XCTAssertEqual(issue.latestComment?.id, "IC_2")
        XCTAssertEqual(issue.latestComment?.isMine, true, "viewerDidAuthorがそのまま乗る")

        let sent = try JSONSerialization.jsonObject(with: capturedBody) as? [String: Any]
        let query = sent?["query"] as? String
        XCTAssertTrue(query?.contains("comments(last: 1)") == true)
        XCTAssertTrue(query?.contains("reviews(last: 1)") == true)
    }

    func testReviewStreamRules() async throws {
        let longBody = String(repeating: "a", count: 250)
        let body = #"""
        {"data": {
          "s0": {"nodes": [{
            "__typename": "PullRequest",
            "id": "PR_1", "title": "T", "url": "https://github.com/o/r/pull/1",
            "number": 1, "updatedAt": "2026-07-01T12:00:00Z", "isDraft": false,
            "repository": {"nameWithOwner": "o/r"},
            "reviews": {"nodes": [{
              "id": "PRR_2", "state": "APPROVED", "bodyText": "lgtm",
              "url": "https://github.com/o/r/pull/1#pullrequestreview-2",
              "viewerDidAuthor": false, "createdAt": "2026-07-02T10:00:00Z",
              "author": {"login": "alice"}
            }]}
          }]},
          "s1": {"nodes": [{
            "__typename": "PullRequest",
            "id": "PR_2", "title": "U", "url": "https://github.com/o/r/pull/2",
            "number": 2, "updatedAt": "2026-07-01T12:00:00Z", "isDraft": false,
            "repository": {"nameWithOwner": "o/r"},
            "reviews": {"nodes": [{
              "id": "PRR_3", "state": "COMMENTED", "bodyText": "\#(longBody)",
              "url": "https://github.com/o/r/pull/2#pullrequestreview-3",
              "viewerDidAuthor": false, "createdAt": "2026-07-02T10:00:00Z",
              "author": {"login": "bob"}
            }]}
          }]}
        }}
        """#
        StubURLProtocol.handler = { _ in (makeHTTPResponse(status: 200), Data(body.utf8)) }

        let results = try await makeClient().fetchSections(configs)

        let approvedOnly = results[0].items?.first?.pullRequest
        XCTAssertNil(approvedOnly?.latestCommentedReview, "COMMENTED以外のレビューはコメント扱いしない")
        XCTAssertNil(approvedOnly?.latestComment, "commentsキーが無くても他フィールドは通常通りデコードされる")
        XCTAssertEqual(approvedOnly?.id, "PR_1")

        let commented = results[1].items?.first?.pullRequest?.latestCommentedReview
        XCTAssertEqual(commented?.url, URL(string: "https://github.com/o/r/pull/2#pullrequestreview-3"),
                       "本文があるレビューはレビュー自身のURLを使う")
        XCTAssertEqual(commented?.excerpt.count, 200, "抜粋は200字に切り詰める")
    }

    func testMapsPartialErrorToTheFailedSection() async throws {
        let body = #"""
        {"data": {
          "s0": {"nodes": []},
          "s1": null
        },
        "errors": [{"message": "invalid query", "path": ["s1"]}]}
        """#
        StubURLProtocol.handler = { _ in (makeHTTPResponse(status: 200), Data(body.utf8)) }

        let results = try await makeClient().fetchSections(configs)

        XCTAssertNotNil(results[0].items)
        XCTAssertNil(results[0].errorMessage)
        XCTAssertNil(results[1].items)
        XCTAssertEqual(results[1].errorMessage, "invalid query")
    }

    func testEmptyConfigsReturnEmptyWithoutRequest() async throws {
        nonisolated(unsafe) var requested = false
        StubURLProtocol.handler = { _ in
            requested = true
            return (makeHTTPResponse(status: 200), Data("{}".utf8))
        }

        let results = try await makeClient().fetchSections([])

        XCTAssertTrue(results.isEmpty)
        XCTAssertFalse(requested)
    }
}

final class GitHubClientTests: XCTestCase {
    override func tearDown() {
        StubURLProtocol.handler = nil
        super.tearDown()
    }

    func testViewerLoginDecodesLoginAndSendsBearerToken() async throws {
        nonisolated(unsafe) var capturedAuth: String?
        StubURLProtocol.handler = { request in
            capturedAuth = request.value(forHTTPHeaderField: "Authorization")
            let body = #"{"data": {"viewer": {"login": "tokibi"}}}"#
            return (makeHTTPResponse(status: 200), Data(body.utf8))
        }

        let login = try await makeClient(token: "gho_secret").viewerLogin()

        XCTAssertEqual(login, "tokibi")
        XCTAssertEqual(capturedAuth, "Bearer gho_secret")
    }

    func testFetchSectionsThrowsGraphQLErrorWhenDataIsNull() async {
        let body = #"{"data": null, "errors": [{"message": "boom"}]}"#
        StubURLProtocol.handler = { _ in (makeHTTPResponse(status: 200), Data(body.utf8)) }

        do {
            _ = try await makeClient().fetchSections([TestData.section()])
            XCTFail("expected GitHubClientError")
        } catch let error as GitHubClientError {
            XCTAssertEqual(error, .graphQL(["boom"]))
        } catch {
            XCTFail("unexpected error: \(error)")
        }
    }

    func testUnauthorizedOn401() async {
        StubURLProtocol.handler = { _ in (makeHTTPResponse(status: 401), Data()) }

        do {
            _ = try await makeClient().fetchSections([TestData.section()])
            XCTFail("expected GitHubClientError")
        } catch let error as GitHubClientError {
            XCTAssertEqual(error, .unauthorized)
        } catch {
            XCTFail("unexpected error: \(error)")
        }
    }

    func testRateLimitedOn403WithResetHeader() async {
        StubURLProtocol.handler = { _ in
            (makeHTTPResponse(status: 403, headers: ["X-RateLimit-Reset": "1780000000"]), Data())
        }

        do {
            _ = try await makeClient().fetchSections([TestData.section()])
            XCTFail("expected GitHubClientError")
        } catch let error as GitHubClientError {
            XCTAssertEqual(error, .rateLimited(resetAt: Date(timeIntervalSince1970: 1_780_000_000)))
        } catch {
            XCTFail("unexpected error: \(error)")
        }
    }
}
