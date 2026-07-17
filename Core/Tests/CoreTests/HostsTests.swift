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

    func testIsValidHostnameAcceptsTypicalHostnames() {
        XCTAssertTrue(GitHubHost.isValidHostname("github.com"))
        XCTAssertTrue(GitHubHost.isValidHostname("ghes.example.com"))
        XCTAssertTrue(GitHubHost.isValidHostname("ghes.example.com:8443"))
        XCTAssertTrue(GitHubHost.isValidHostname("10.0.0.1"))
    }

    func testIsValidHostnameRejectsUnsafeStrings() {
        XCTAssertFalse(GitHubHost.isValidHostname(""))
        XCTAssertFalse(GitHubHost.isValidHostname("bad host"))
        XCTAssertFalse(GitHubHost.isValidHostname("ghes.example.com@evil.com"), "userinfoの紛れ込み")
        XCTAssertFalse(GitHubHost.isValidHostname("ghes.example.com/path"))
        XCTAssertFalse(GitHubHost.isValidHostname("ghes.example.com?x"))
        XCTAssertFalse(GitHubHost.isValidHostname("-lead.example.com"))
        XCTAssertFalse(GitHubHost.isValidHostname("trail.example.com-"))
        XCTAssertFalse(GitHubHost.isValidHostname("Upper.Example.com"), "小文字化はUI側の責務")
        XCTAssertFalse(GitHubHost.isValidHostname("ghes.example.com:"))
        XCTAssertFalse(GitHubHost.isValidHostname("ghes.example.com:abc"))
        XCTAssertFalse(GitHubHost.isValidHostname("ghes.example.com:0"))
        XCTAssertFalse(GitHubHost.isValidHostname("ghes.example.com:1:2"))
    }

    func testEndpointWithInvalidHostnameFallsBackWithoutCrashing() {
        // 検証をすり抜けた保存データがあってもクラッシュせず、必ず失敗するホストに落ちる
        let host = GitHubHost(id: UUID(), hostname: "ghes.example.com@evil.com")

        XCTAssertEqual(host.endpoint.graphQLURL.host(), "invalid.invalid")
        XCTAssertEqual(host.endpoint.restBaseURL.host(), "invalid.invalid")
    }

    func testEndpointSupportsPort() {
        let host = GitHubHost(id: UUID(), hostname: "ghes.example.com:8443")

        XCTAssertEqual(host.endpoint.graphQLURL.absoluteString, "https://ghes.example.com:8443/api/graphql")
        XCTAssertEqual(host.endpoint.restBaseURL.absoluteString, "https://ghes.example.com:8443/api/v3")
    }

    func testDecodeLegacyDataWithoutPerHostSettingsUsesDefaults() throws {
        // pollInterval / includeInBadge / notifyOnNewNotification(Phase 12)導入以前の保存データ
        let json = #"{"id":"11111111-0000-4000-8000-000000000001","hostname":"ghes.example.com"}"#

        let host = try JSONDecoder().decode(GitHubHost.self, from: Data(json.utf8))

        XCTAssertEqual(host.pollInterval, 60)
        XCTAssertTrue(host.includeInBadge)
        XCTAssertTrue(host.notifyOnNewNotification)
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

    func testLoadReturnsDotComOnCorruptData() {
        defaults.set(Data("garbage".utf8), forKey: "hosts.v1")
        let store = HostStore(defaults: defaults)

        XCTAssertEqual(store.load(), [.dotCom])
    }

    func testLoadDropsInvalidHostnames() {
        let store = HostStore(defaults: defaults)
        let ghes = GitHubHost(id: UUID(), hostname: "ghes.example.com")
        let invalid = GitHubHost(id: UUID(), hostname: "ghes.example.com@evil.com")

        store.save([ghes, invalid])

        XCTAssertEqual(store.load(), [.dotCom, ghes])
    }

    func testLoadDropsDuplicateHostnames() {
        let store = HostStore(defaults: defaults)
        let ghes = GitHubHost(id: UUID(), hostname: "ghes.example.com")
        let ghesAgain = GitHubHost(id: UUID(), hostname: "ghes.example.com")
        let dotComAgain = GitHubHost(id: UUID(), hostname: "github.com")

        store.save([ghes, ghesAgain, dotComAgain])

        XCTAssertEqual(store.load(), [.dotCom, ghes],
                       "同じホスト名の重複登録は先勝ち(二重ポーリング・通知の重複を防ぐ)")
    }

    func testLoadPreservesDotComSettings() {
        let store = HostStore(defaults: defaults)
        var dotCom = GitHubHost.dotCom
        dotCom.pollInterval = 300
        dotCom.includeInBadge = false
        dotCom.notifyOnNewNotification = false
        let ghes = GitHubHost(id: UUID(), hostname: "ghes.example.com", pollInterval: 30)

        store.save([dotCom, ghes])
        let loaded = store.load()

        XCTAssertEqual(loaded.first?.id, GitHubHost.dotCom.id)
        XCTAssertEqual(loaded.first?.pollInterval, 300)
        XCTAssertEqual(loaded.first?.includeInBadge, false)
        XCTAssertEqual(loaded.first?.notifyOnNewNotification, false)
        XCTAssertEqual(loaded.dropFirst().first?.pollInterval, 30)
    }

    func testLoadForcesDotComIdentityWhileKeepingSettings() {
        // dotCom idのエントリのhostnameが書き換わっていても、設定だけ引き継いでid・hostnameは固定する
        let store = HostStore(defaults: defaults)
        var tampered = GitHubHost.dotCom
        tampered.hostname = "evil.example.com"
        tampered.pollInterval = 30

        store.save([tampered])
        let loaded = store.load()

        XCTAssertEqual(loaded.count, 1)
        XCTAssertEqual(loaded.first?.hostname, "github.com")
        XCTAssertEqual(loaded.first?.id, GitHubHost.dotCom.id)
        XCTAssertEqual(loaded.first?.pollInterval, 30)
    }
}
