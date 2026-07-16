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
        XCTAssertEqual(calls, [FakeRunner.Call(executable: "gh", arguments: ["auth", "token"])])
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
