import Foundation

public enum TokenError: Error, Equatable {
    case ghNotInstalled
    case notLoggedIn(String)
}

/// `gh auth token --hostname <host>` で取得したトークンをメモリにのみ保持する(hostname単位)。
public actor TokenProvider {
    private let runner: any CommandRunning
    private var cached: [String: String] = [:]

    public init(runner: any CommandRunning = ProcessCommandRunner()) {
        self.runner = runner
    }

    public func token(hostname: String = "github.com", forceRefresh: Bool = false) async throws -> String {
        if !forceRefresh, let cached = cached[hostname] {
            return cached
        }

        let output: String
        do {
            output = try await runner.run("gh", ["auth", "token", "--hostname", hostname])
        } catch is CommandError {
            throw TokenError.ghNotInstalled
        } catch let failure as CommandFailure {
            throw TokenError.notLoggedIn(failure.stderr)
        }

        let token = output.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !token.isEmpty else {
            throw TokenError.notLoggedIn("gh auth token returned no output")
        }
        cached[hostname] = token
        return token
    }
}
