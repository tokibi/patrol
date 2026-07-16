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
            "subject": {"title": "Fix bug", "url": "https://api.github.com/repos/o/r/pulls/12", "type": "PullRequest"},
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
        XCTAssertEqual(items[0].id, "1001")
        XCTAssertEqual(items[0].title, "Fix bug")
        XCTAssertEqual(items[0].repository, "o/r")
        XCTAssertEqual(items[0].reason, "review_requested")
        XCTAssertEqual(items[0].webURL, URL(string: "https://github.com/o/r/pull/12"))
        XCTAssertEqual(items[1].webURL, URL(string: "https://github.com/o/r/issues/34"))
        XCTAssertEqual(items[2].webURL, URL(string: "https://github.com/o/r"),
                       "subject.urlがnullならリポジトリトップにフォールバック")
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
