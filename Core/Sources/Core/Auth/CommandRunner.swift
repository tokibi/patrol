import Foundation

public enum CommandError: Error, Equatable {
    case executableNotFound
}

public struct CommandFailure: Error, Equatable {
    public let exitCode: Int32
    public let stderr: String

    public init(exitCode: Int32, stderr: String) {
        self.exitCode = exitCode
        self.stderr = stderr
    }
}

public protocol CommandRunning: Sendable {
    /// 成功時はstdoutを返す。実行ファイルが見つからなければ `CommandError.executableNotFound`、
    /// 非0終了なら `CommandFailure` を投げる。
    func run(_ executable: String, _ arguments: [String]) async throws -> String
}

public struct ProcessCommandRunner: CommandRunning {
    public init() {}

    public func run(_ executable: String, _ arguments: [String]) async throws -> String {
        // Process/PipeはSendableでないため、生成から終了待ちまでを1つのdetached task内に閉じる。
        try await Task.detached {
            let process = Process()
            // PATH解決をenvに任せる。実行ファイルが無い場合はenvが127で終了する。
            process.executableURL = URL(fileURLWithPath: "/usr/bin/env")
            process.arguments = [executable] + arguments

            let stdoutPipe = Pipe()
            let stderrPipe = Pipe()
            process.standardOutput = stdoutPipe
            process.standardError = stderrPipe

            do {
                try process.run()
            } catch {
                throw CommandError.executableNotFound
            }

            // waitUntilExitの前にパイプを読み切る(出力がパイプバッファを超えるとデッドロックするため)。
            let stdoutData = stdoutPipe.fileHandleForReading.readDataToEndOfFile()
            let stderrData = stderrPipe.fileHandleForReading.readDataToEndOfFile()
            process.waitUntilExit()

            switch process.terminationStatus {
            case 0:
                return String(decoding: stdoutData, as: UTF8.self)
            case 127:
                throw CommandError.executableNotFound
            case let code:
                let stderr = String(decoding: stderrData, as: UTF8.self)
                    .trimmingCharacters(in: .whitespacesAndNewlines)
                throw CommandFailure(exitCode: code, stderr: stderr)
            }
        }.value
    }
}
