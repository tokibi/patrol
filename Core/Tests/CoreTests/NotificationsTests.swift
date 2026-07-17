import Foundation
import XCTest
import Core

final class NotificationsTests: XCTestCase {
    override func tearDown() {
        StubURLProtocol.handler = nil
        super.tearDown()
    }

    func testUpdatedDecodesItemsAndDerivesWebURLs() async throws {
        let body = #"""
        [
          {
            "id": "1001",
            "reason": "review_requested",
            "updated_at": "2026-07-01T12:00:00Z",
            "subject": {"title": "Fix bug", "url": "https://api.github.com/repos/o/r/pulls/12",
                        "latest_comment_url": "https://api.github.com/repos/o/r/issues/comments/999",
                        "type": "PullRequest"},
            "repository": {"full_name": "o/r", "html_url": "https://github.com/o/r"}
          },
          {
            "id": "1002",
            "reason": "mention",
            "updated_at": "2026-07-02T12:00:00Z",
            "subject": {"title": "Broken", "url": "https://api.github.com/repos/o/r/issues/34", "type": "Issue"},
            "repository": {"full_name": "o/r", "html_url": "https://github.com/o/r"}
          },
          {
            "id": "1003",
            "reason": "ci_activity",
            "updated_at": "2026-07-03T12:00:00Z",
            "subject": {"title": "CI failed", "url": null, "type": "CheckSuite"},
            "repository": {"full_name": "o/r", "html_url": "https://github.com/o/r"}
          }
        ]
        """#
        nonisolated(unsafe) var capturedIfModifiedSince: String? = "sentinel"
        StubURLProtocol.handler = { request in
            capturedIfModifiedSince = request.value(forHTTPHeaderField: "If-Modified-Since")
            let headers = [
                "Last-Modified": "Wed, 01 Jul 2026 12:00:00 GMT",
                "X-Poll-Interval": "60",
            ]
            return (makeHTTPResponse(status: 200, headers: headers), Data(body.utf8))
        }

        let result = try await makeClient().fetchNotifications(ifModifiedSince: nil)

        guard case let .updated(items, lastModified, pollInterval) = result else {
            XCTFail("expected .updated, got \(result)")
            return
        }
        XCTAssertNil(capturedIfModifiedSince, "引数nilならIf-Modified-Sinceを送らない")
        XCTAssertEqual(lastModified, "Wed, 01 Jul 2026 12:00:00 GMT")
        XCTAssertEqual(pollInterval, 60)

        XCTAssertEqual(items.count, 3)
        XCTAssertEqual(items[0].threadID, "1001")
        XCTAssertEqual(items[0].title, "Fix bug")
        XCTAssertEqual(items[0].repository, "o/r")
        XCTAssertEqual(items[0].reason, "review_requested")
        XCTAssertEqual(items[0].webURL, URL(string: "https://github.com/o/r/pull/12"))
        XCTAssertEqual(items[0].latestCommentURL, URL(string: "https://api.github.com/repos/o/r/issues/comments/999"))
        XCTAssertNil(items[2].latestCommentURL, "latest_comment_urlがないスレッドはnil")
        XCTAssertEqual(items[1].webURL, URL(string: "https://github.com/o/r/issues/34"))
        XCTAssertEqual(items[2].webURL, URL(string: "https://github.com/o/r"),
                       "subject.urlがnullならリポジトリトップにフォールバック")
    }

    func testFetchCommentDecodesAuthorTrimmedBodyAndHTMLURL() async throws {
        let body = #"""
        {"body": "  LGTM!\n直しておきました  ",
         "html_url": "https://github.com/o/r/pull/12#issuecomment-999",
         "user": {"login": "alice"}}
        """#
        nonisolated(unsafe) var capturedURL: URL?
        StubURLProtocol.handler = { request in
            capturedURL = request.url
            return (makeHTTPResponse(status: 200), Data(body.utf8))
        }
        let url = URL(string: "https://api.github.com/repos/o/r/issues/comments/999")!

        let excerpt = try await makeClient().fetchComment(url: url)

        XCTAssertEqual(capturedURL, url)
        XCTAssertEqual(excerpt.author, "alice")
        XCTAssertEqual(excerpt.body, "LGTM!\n直しておきました")
        XCTAssertEqual(excerpt.htmlURL, URL(string: "https://github.com/o/r/pull/12#issuecomment-999"))
    }

    func testFetchCommentRefusesURLOutsideClientHost() async {
        // latest_comment_urlはサーバー提供値。自ホスト外にはリクエスト自体を送らない
        nonisolated(unsafe) var requested = false
        StubURLProtocol.handler = { _ in
            requested = true
            return (makeHTTPResponse(status: 200), Data("{}".utf8))
        }
        let foreign = URL(string: "https://collector.example/x")!

        do {
            _ = try await makeClient().fetchComment(url: foreign)
            XCTFail("expected GitHubClientError")
        } catch let error as GitHubClientError {
            XCTAssertEqual(error, .untrustedURL(foreign))
        } catch {
            XCTFail("unexpected error: \(error)")
        }
        XCTAssertFalse(requested, "トークン付きリクエストを送らない")
    }

    func testFetchCommentRefusesNonHTTPSURL() async {
        nonisolated(unsafe) var requested = false
        StubURLProtocol.handler = { _ in
            requested = true
            return (makeHTTPResponse(status: 200), Data("{}".utf8))
        }
        let insecure = URL(string: "http://api.github.com/repos/o/r/issues/comments/1")!

        do {
            _ = try await makeClient().fetchComment(url: insecure)
            XCTFail("expected GitHubClientError")
        } catch let error as GitHubClientError {
            XCTAssertEqual(error, .untrustedURL(insecure))
        } catch {
            XCTFail("unexpected error: \(error)")
        }
        XCTAssertFalse(requested)
    }

    func testMarkNotificationReadSendsPatchToThread() async throws {
        nonisolated(unsafe) var capturedMethod: String?
        nonisolated(unsafe) var capturedPath: String?
        StubURLProtocol.handler = { request in
            capturedMethod = request.httpMethod
            capturedPath = request.url?.path
            return (makeHTTPResponse(status: 205), Data())
        }

        try await makeClient().markNotificationRead(threadID: "123")

        XCTAssertEqual(capturedMethod, "PATCH")
        XCTAssertEqual(capturedPath, "/notifications/threads/123")
    }

    func testMarkAllNotificationsReadSendsPut() async throws {
        nonisolated(unsafe) var capturedMethod: String?
        nonisolated(unsafe) var capturedPath: String?
        StubURLProtocol.handler = { request in
            capturedMethod = request.httpMethod
            capturedPath = request.url?.path
            return (makeHTTPResponse(status: 202), Data())
        }

        try await makeClient().markAllNotificationsRead()

        XCTAssertEqual(capturedMethod, "PUT")
        XCTAssertEqual(capturedPath, "/notifications")
    }

    func testNotModifiedSendsIfModifiedSinceHeader() async throws {
        nonisolated(unsafe) var capturedIfModifiedSince: String?
        StubURLProtocol.handler = { request in
            capturedIfModifiedSince = request.value(forHTTPHeaderField: "If-Modified-Since")
            return (makeHTTPResponse(status: 304, headers: ["X-Poll-Interval": "120"]), Data())
        }

        let result = try await makeClient()
            .fetchNotifications(ifModifiedSince: "Wed, 01 Jul 2026 12:00:00 GMT")

        XCTAssertEqual(capturedIfModifiedSince, "Wed, 01 Jul 2026 12:00:00 GMT")
        XCTAssertEqual(result, .notModified(pollInterval: 120))
    }
}
