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
