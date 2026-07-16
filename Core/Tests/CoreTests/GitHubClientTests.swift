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
            "commits": {"nodes": [{"commit": {"statusCheckRollup": {"state": "SUCCESS"}}}]}
          }]},
          "s1": {"nodes": [{
            "__typename": "Issue",
            "id": "I_1", "title": "Broken", "url": "https://github.com/o/r/issues/34",
            "number": 34, "updatedAt": "2026-07-03T12:00:00Z",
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
        XCTAssertEqual(results[1].items?.count, 1)
        XCTAssertEqual(results[1].items?.first?.id, "I_1")
        XCTAssertNil(results[1].items?.first?.pullRequest)

        let sent = try JSONSerialization.jsonObject(with: capturedBody) as? [String: Any]
        let variables = sent?["variables"] as? [String: String]
        XCTAssertEqual(variables?["q0"], "is:open is:pr review-requested:@me label:need_review")
        XCTAssertEqual(variables?["q1"], "is:open is:issue assignee:@me")
        let query = sent?["query"] as? String
        XCTAssertTrue(query?.contains("$q0: String!") == true)
        XCTAssertTrue(query?.contains("s1: search(query: $q1") == true)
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

    func testFetchItemsDecodesAllSections() async throws {
        let body = #"""
        {"data": {
          "reviewRequested": {"nodes": [{
            "id": "PR_rr1", "title": "Review me", "url": "https://github.com/o/r/pull/12",
            "number": 12, "updatedAt": "2026-07-01T12:00:00Z", "isDraft": false,
            "repository": {"nameWithOwner": "o/r"},
            "reviewDecision": "REVIEW_REQUIRED",
            "commits": {"nodes": [{"commit": {"statusCheckRollup": {"state": "FAILURE"}}}]}
          }]},
          "myPRs": {"nodes": [{
            "id": "PR_my1", "title": "My draft", "url": "https://github.com/o/r/pull/13",
            "number": 13, "updatedAt": "2026-07-02T12:00:00Z", "isDraft": true,
            "repository": {"nameWithOwner": "o/r"},
            "reviewDecision": null,
            "commits": {"nodes": [{"commit": {"statusCheckRollup": null}}]}
          }]},
          "assignedIssues": {"nodes": [
            {},
            {
              "id": "I_1", "title": "Broken", "url": "https://github.com/o/r/issues/34",
              "number": 34, "updatedAt": "2026-07-03T12:00:00Z",
              "repository": {"nameWithOwner": "o/r"}
            }
          ]}
        }}
        """#
        StubURLProtocol.handler = { _ in (makeHTTPResponse(status: 200), Data(body.utf8)) }

        let items = try await makeClient().fetchItems()

        let rr = try XCTUnwrap(items.reviewRequested)
        XCTAssertEqual(rr.count, 1)
        XCTAssertEqual(rr[0].id, "PR_rr1")
        XCTAssertEqual(rr[0].ciState, .failure)
        XCTAssertEqual(rr[0].reviewDecision, .reviewRequired)
        XCTAssertEqual(rr[0].repository, "o/r")
        XCTAssertEqual(rr[0].number, 12)

        let my = try XCTUnwrap(items.myPRs)
        XCTAssertEqual(my.count, 1)
        XCTAssertTrue(my[0].isDraft)
        XCTAssertEqual(my[0].ciState, .none)
        XCTAssertEqual(my[0].reviewDecision, .none)

        let issues = try XCTUnwrap(items.assignedIssues)
        XCTAssertEqual(issues.count, 1, "空ノード({})は除外される")
        XCTAssertEqual(issues[0].id, "I_1")
        XCTAssertEqual(issues[0].number, 34)
    }

    func testFetchItemsKeepsOtherSectionsOnPartialError() async throws {
        let body = #"""
        {"data": {
          "reviewRequested": {"nodes": []},
          "myPRs": null,
          "assignedIssues": {"nodes": []}
        },
        "errors": [{"message": "timeout on myPRs"}]}
        """#
        StubURLProtocol.handler = { _ in (makeHTTPResponse(status: 200), Data(body.utf8)) }

        let items = try await makeClient().fetchItems()

        XCTAssertNil(items.myPRs)
        XCTAssertNotNil(items.reviewRequested)
        XCTAssertNotNil(items.assignedIssues)
    }

    func testFetchItemsThrowsGraphQLErrorWhenDataIsNull() async {
        let body = #"{"data": null, "errors": [{"message": "boom"}]}"#
        StubURLProtocol.handler = { _ in (makeHTTPResponse(status: 200), Data(body.utf8)) }

        do {
            _ = try await makeClient().fetchItems()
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
            _ = try await makeClient().fetchItems()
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
            _ = try await makeClient().fetchItems()
            XCTFail("expected GitHubClientError")
        } catch let error as GitHubClientError {
            XCTAssertEqual(error, .rateLimited(resetAt: Date(timeIntervalSince1970: 1_780_000_000)))
        } catch {
            XCTFail("unexpected error: \(error)")
        }
    }
}
