import Foundation
import XCTest
import Core

/// 結果列を順に返し、呼び出しを記録する `CommandRunning` モック。
actor FakeRunner: CommandRunning {
    struct Call: Equatable {
        let executable: String
        let arguments: [String]
    }

    private(set) var calls: [Call] = []
    private var results: [Result<String, any Error>]

    init(results: [Result<String, any Error>]) {
        self.results = results
    }

    func run(_ executable: String, _ arguments: [String]) async throws -> String {
        calls.append(Call(executable: executable, arguments: arguments))
        return try results.removeFirst().get()
    }
}

final class TokenProviderTests: XCTestCase {
    func testReturnsTrimmedTokenAndCachesIt() async throws {
        let runner = FakeRunner(results: [.success("  gho_abc123\n")])
        let provider = TokenProvider(runner: runner)

        let first = try await provider.token()
        let second = try await provider.token()

        XCTAssertEqual(first, "gho_abc123")
        XCTAssertEqual(second, "gho_abc123")
        let calls = await runner.calls
        XCTAssertEqual(calls, [FakeRunner.Call(
            executable: "gh",
            arguments: ["auth", "token", "--hostname", "github.com"]
        )], "引数なしはgithub.comとして取得する")
    }

    func testCachesTokensPerHostname() async throws {
        let runner = FakeRunner(results: [.success("tok_com\n"), .success("tok_ghes\n")])
        let provider = TokenProvider(runner: runner)

        let dotCom = try await provider.token()
        let ghes = try await provider.token(hostname: "ghes.example.com")
        let dotComAgain = try await provider.token()
        let ghesAgain = try await provider.token(hostname: "ghes.example.com")

        XCTAssertEqual(dotCom, "tok_com")
        XCTAssertEqual(ghes, "tok_ghes")
        XCTAssertEqual(dotComAgain, "tok_com", "別ホストの取得でキャッシュが壊れない")
        XCTAssertEqual(ghesAgain, "tok_ghes")
        let calls = await runner.calls
        XCTAssertEqual(calls.map(\.arguments), [
            ["auth", "token", "--hostname", "github.com"],
            ["auth", "token", "--hostname", "ghes.example.com"],
        ])
    }

    func testForceRefreshRerunsCommand() async throws {
        let runner = FakeRunner(results: [.success("tok1\n"), .success("tok2\n")])
        let provider = TokenProvider(runner: runner)

        _ = try await provider.token()
        let refreshed = try await provider.token(forceRefresh: true)

        XCTAssertEqual(refreshed, "tok2")
        let callCount = await runner.calls.count
        XCTAssertEqual(callCount, 2)
    }

    func testForceRefreshOnlyInvalidatesThatHost() async throws {
        let runner = FakeRunner(results: [.success("tok_com\n"), .success("tok_ghes1\n"), .success("tok_ghes2\n")])
        let provider = TokenProvider(runner: runner)

        _ = try await provider.token()
        _ = try await provider.token(hostname: "ghes.example.com")
        let refreshed = try await provider.token(hostname: "ghes.example.com", forceRefresh: true)
        let dotCom = try await provider.token()

        XCTAssertEqual(refreshed, "tok_ghes2")
        XCTAssertEqual(dotCom, "tok_com", "他ホストのforceRefreshはgithub.comのキャッシュに影響しない")
        let callCount = await runner.calls.count
        XCTAssertEqual(callCount, 3)
    }

    func testNotLoggedInHostDoesNotAffectOtherHosts() async throws {
        let failure = CommandFailure(exitCode: 1, stderr: "not logged in to ghes.example.com")
        let runner = FakeRunner(results: [.success("tok_com\n"), .failure(failure)])
        let provider = TokenProvider(runner: runner)

        let dotCom = try await provider.token()
        do {
            _ = try await provider.token(hostname: "ghes.example.com")
            XCTFail("expected TokenError")
        } catch let error as TokenError {
            XCTAssertEqual(error, .notLoggedIn("not logged in to ghes.example.com"))
        } catch {
            XCTFail("unexpected error: \(error)")
        }

        XCTAssertEqual(dotCom, "tok_com")
        let cached = try await provider.token()
        XCTAssertEqual(cached, "tok_com", "失敗した別ホストがgithub.comのキャッシュを壊さない")
    }

    func testExecutableNotFoundMapsToGhNotInstalled() async {
        let runner = FakeRunner(results: [.failure(CommandError.executableNotFound)])
        let provider = TokenProvider(runner: runner)

        do {
            _ = try await provider.token()
            XCTFail("expected TokenError")
        } catch let error as TokenError {
            XCTAssertEqual(error, .ghNotInstalled)
        } catch {
            XCTFail("unexpected error: \(error)")
        }
    }

    func testNonZeroExitMapsToNotLoggedInWithStderr() async {
        let failure = CommandFailure(exitCode: 1, stderr: "not logged in to any hosts")
        let runner = FakeRunner(results: [.failure(failure)])
        let provider = TokenProvider(runner: runner)

        do {
            _ = try await provider.token()
            XCTFail("expected TokenError")
        } catch let error as TokenError {
            XCTAssertEqual(error, .notLoggedIn("not logged in to any hosts"))
        } catch {
            XCTFail("unexpected error: \(error)")
        }
    }

    func testEmptyOutputMapsToNotLoggedIn() async {
        let runner = FakeRunner(results: [.success("\n")])
        let provider = TokenProvider(runner: runner)

        do {
            _ = try await provider.token()
            XCTFail("expected TokenError")
        } catch let error as TokenError {
            guard case .notLoggedIn = error else {
                XCTFail("expected .notLoggedIn, got \(error)")
                return
            }
        } catch {
            XCTFail("unexpected error: \(error)")
        }
    }
}

/// 実プロセスを起動するsmokeテスト。gh には依存しない。
final class ProcessCommandRunnerTests: XCTestCase {
    func testCapturesStdoutOfRealProcess() async throws {
        let runner = ProcessCommandRunner()
        let output = try await runner.run("echo", ["hello"])
        XCTAssertEqual(output, "hello\n")
    }

    func testMissingExecutableThrowsExecutableNotFound() async {
        let runner = ProcessCommandRunner()
        do {
            _ = try await runner.run("definitely-not-a-real-command-xyz", [])
            XCTFail("expected CommandError")
        } catch let error as CommandError {
            XCTAssertEqual(error, .executableNotFound)
        } catch {
            XCTFail("unexpected error: \(error)")
        }
    }
}
