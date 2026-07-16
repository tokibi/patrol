import Foundation

public enum TokenError: Error, Equatable {
    case ghNotInstalled
    case notLoggedIn(String)
}

/// `gh auth token` で取得したトークンをメモリにのみ保持する。
public actor TokenProvider {
    private let runner: any CommandRunning
    private var cached: String?

    public init(runner: any CommandRunning = ProcessCommandRunner()) {
        self.runner = runner
    }

    public func token(forceRefresh: Bool = false) async throws -> String {
        if !forceRefresh, let cached {
            return cached
        }

        let output: String
        do {
            output = try await runner.run("gh", ["auth", "token"])
        } catch is CommandError {
            throw TokenError.ghNotInstalled
        } catch let failure as CommandFailure {
            throw TokenError.notLoggedIn(failure.stderr)
        }

        let token = output.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !token.isEmpty else {
            throw TokenError.notLoggedIn("gh auth token returned no output")
        }
        cached = token
        return token
    }
}
