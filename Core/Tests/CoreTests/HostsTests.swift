import Foundation
import XCTest
import Core

final class GitHubHostTests: XCTestCase {
    func testDotComEndpointMatchesExistingConstant() {
        XCTAssertEqual(GitHubHost.dotCom.hostname, "github.com")
        XCTAssertEqual(GitHubHost.dotCom.endpoint.graphQLURL, GitHubEndpoint.dotCom.graphQLURL)
        XCTAssertEqual(GitHubHost.dotCom.endpoint.restBaseURL, GitHubEndpoint.dotCom.restBaseURL)
    }

    func testGHESEndpointIsDerivedFromHostname() {
        let host = GitHubHost(id: UUID(), hostname: "ghes.example.com")

        XCTAssertEqual(host.endpoint.graphQLURL.absoluteString, "https://ghes.example.com/api/graphql")
        XCTAssertEqual(host.endpoint.restBaseURL.absoluteString, "https://ghes.example.com/api/v3")
    }

    func testHostnameGitHubComAlwaysUsesDotComEndpoint() {
        // dotComと異なるidでも、hostnameがgithub.comならエンドポイントはapi.github.com
        let host = GitHubHost(id: UUID(), hostname: "github.com")

        XCTAssertEqual(host.endpoint.graphQLURL, GitHubEndpoint.dotCom.graphQLURL)
        XCTAssertEqual(host.endpoint.restBaseURL, GitHubEndpoint.dotCom.restBaseURL)
    }

    func testDotComIDIsStable() {
        XCTAssertEqual(GitHubHost.dotCom.id, GitHubHost.dotCom.id)
        XCTAssertEqual(GitHubHost.dotCom, GitHubHost.dotCom)
    }
}

@MainActor
final class HostStoreTests: XCTestCase {
    private var defaults: UserDefaults!

    override func setUp() {
        super.setUp()
        defaults = UserDefaults(suiteName: "HostStoreTests")!
        defaults.removePersistentDomain(forName: "HostStoreTests")
    }

    func testLoadReturnsDotComWhenNothingSaved() {
        let store = HostStore(defaults: defaults)

        XCTAssertEqual(store.load(), [.dotCom])
    }

    func testSaveThenLoadRoundTrips() {
        let store = HostStore(defaults: defaults)
        let ghes = GitHubHost(id: UUID(), hostname: "ghes.example.com")

        store.save([.dotCom, ghes])

        XCTAssertEqual(store.load(), [.dotCom, ghes])
    }

    func testLoadPrependsDotComWhenMissing() {
        let store = HostStore(defaults: defaults)
        let ghes = GitHubHost(id: UUID(), hostname: "ghes.example.com")

        store.save([ghes])

        XCTAssertEqual(store.load(), [.dotCom, ghes])
    }

    func testLoadKeepsDotComFirst() {
        let store = HostStore(defaults: defaults)
        let ghes = GitHubHost(id: UUID(), hostname: "ghes.example.com")

        store.save([ghes, .dotCom])

        XCTAssertEqual(store.load(), [.dotCom, ghes])
    }
}
