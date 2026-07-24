import Foundation
import os

/// メインスレッドのハング(=UIフリーズ)を検知し、その最中にsample(1)で
/// 全スレッドのスタックを採取して ~/Library/Logs/GHMenubar/ に保存する。
///
/// バックグラウンドのタイマーがメインキューへ定期的にpingを送り、応答が
/// ないまま閾値を超えたらハングとみなす。採取はハング1回につき1度。
/// 検知・回復・採取の記録は hang-watchdog.log にも追記する(`open`起動では
/// stdoutが捨てられるため、printだけでは残らない)。
final class HangWatchdog: Sendable {
    /// これ以上メインスレッドが無応答ならハングとみなす秒数。
    /// スクロール中の一時的な引っかかり(数百ms)では発火しない値にする
    private static let hangThreshold: TimeInterval = 2.0
    /// pingとハング判定の周期
    private static let tickInterval: TimeInterval = 0.5
    /// sample(1)の採取時間(秒)
    private static let sampleDuration = 5
    /// 採取の最短間隔(連発してディスクを埋めないため)
    private static let captureCooldown: TimeInterval = 30

    private struct State {
        /// 応答待ちのpingの送信時刻(nilなら待ちなし)
        var pingSentAt: DispatchTime?
        /// 検知中のハングの開始時刻(=応答が返らなかったpingの送信時刻)
        var hangStartedAt: DispatchTime?
        var lastCaptureAt: DispatchTime?
        var captureRunning = false
    }

    private let state = OSAllocatedUnfairLock(initialState: State())
    private let timerQueue = DispatchQueue(label: "HangWatchdog.timer", qos: .utility)
    /// 採取(sample実行の待ち合わせ)とログ追記はこちらで直列に行う
    private let captureQueue = DispatchQueue(label: "HangWatchdog.capture", qos: .utility)
    private let timer: DispatchSourceTimer

    init() {
        timer = DispatchSource.makeTimerSource(queue: timerQueue)
    }

    func start() {
        timer.schedule(
            deadline: .now() + Self.tickInterval,
            repeating: Self.tickInterval,
            leeway: .milliseconds(100)
        )
        timer.setEventHandler { [weak self] in self?.tick() }
        timer.resume()
    }

    // MARK: - 検知

    private func tick() {
        let now = DispatchTime.now()
        enum Action {
            case ping
            case hangDetected(shouldCapture: Bool)
            case none
        }
        let action: Action = state.withLock { state in
            guard let sentAt = state.pingSentAt else {
                state.pingSentAt = now
                return .ping
            }
            // 応答待ちが続いている。ハング未確定かつ閾値超過なら確定させる
            guard state.hangStartedAt == nil,
                  Self.seconds(from: sentAt, to: now) >= Self.hangThreshold else { return .none }
            state.hangStartedAt = sentAt
            let cooledDown = state.lastCaptureAt
                .map { Self.seconds(from: $0, to: now) >= Self.captureCooldown } ?? true
            let shouldCapture = !state.captureRunning && cooledDown
            if shouldCapture {
                state.captureRunning = true
            }
            return .hangDetected(shouldCapture: shouldCapture)
        }
        switch action {
        case .ping:
            DispatchQueue.main.async { [weak self] in self?.pong() }
        case let .hangDetected(shouldCapture):
            log("main thread unresponsive (>= \(Self.hangThreshold)s)"
                + (shouldCapture ? ", sampling for \(Self.sampleDuration)s" : ""))
            if shouldCapture {
                captureQueue.async { [weak self] in self?.captureSample() }
            }
        case .none:
            break
        }
    }

    /// メインキューで実行される。ここが動く=メインスレッドは生きている
    private func pong() {
        let now = DispatchTime.now()
        let hangDuration: TimeInterval? = state.withLock { state in
            state.pingSentAt = nil
            guard let startedAt = state.hangStartedAt else { return nil }
            state.hangStartedAt = nil
            return Self.seconds(from: startedAt, to: now)
        }
        if let hangDuration {
            log(String(format: "main thread recovered after %.1fs", hangDuration))
        }
    }

    // MARK: - 採取

    private func captureSample() {
        let pid = ProcessInfo.processInfo.processIdentifier
        let directory = Self.logDirectory
        try? FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
        let stamp = Self.filenameStamp()
        let sampleURL = directory.appendingPathComponent("hang-\(stamp).sample.txt")
        let threadsURL = directory.appendingPathComponent("hang-\(stamp).threads.txt")

        // スレッド別CPU使用率。どのスレッドが回っているかをsampleと突き合わせる
        let threads = Self.run("/bin/ps", ["-M", "-p", "\(pid)"])
        try? threads.output.write(to: threadsURL, atomically: true, encoding: .utf8)

        // ハングの真っ最中に自プロセスをsampleする(レポートは-fileで直接書き出す)
        let result = Self.run(
            "/usr/bin/sample",
            ["\(pid)", "\(Self.sampleDuration)", "-file", sampleURL.path, "-mayDie"]
        )
        if result.status == 0 {
            log("captured \(sampleURL.lastPathComponent)")
        } else {
            log("sample failed (exit \(result.status)): \(result.output.trimmingCharacters(in: .whitespacesAndNewlines))")
        }

        state.withLock { state in
            state.captureRunning = false
            state.lastCaptureAt = .now()
        }
    }

    /// 同期実行してstdout/stderrをまとめて返す(captureQueue上でのみ呼ぶ)
    private static func run(_ path: String, _ arguments: [String]) -> (status: Int32, output: String) {
        let process = Process()
        process.executableURL = URL(fileURLWithPath: path)
        process.arguments = arguments
        let pipe = Pipe()
        process.standardOutput = pipe
        process.standardError = pipe
        do {
            try process.run()
        } catch {
            return (-1, "\(error)")
        }
        // waitUntilExitより先に読み切る(パイプが詰まるとデッドロックするため)
        let data = pipe.fileHandleForReading.readDataToEndOfFile()
        process.waitUntilExit()
        return (process.terminationStatus, String(data: data, encoding: .utf8) ?? "")
    }

    // MARK: - ログ

    private func log(_ message: String) {
        print("[HangWatchdog] \(message)")
        let line = "\(Date.now.ISO8601Format(.iso8601(timeZone: .current))) \(message)\n"
        captureQueue.async {
            Self.append(line, to: Self.logDirectory.appendingPathComponent("hang-watchdog.log"))
        }
    }

    private static func append(_ line: String, to url: URL) {
        guard let data = line.data(using: .utf8) else { return }
        let manager = FileManager.default
        if !manager.fileExists(atPath: url.path) {
            try? manager.createDirectory(at: url.deletingLastPathComponent(), withIntermediateDirectories: true)
            manager.createFile(atPath: url.path, contents: nil)
        }
        guard let handle = try? FileHandle(forWritingTo: url) else { return }
        defer { try? handle.close() }
        _ = try? handle.seekToEnd()
        try? handle.write(contentsOf: data)
    }

    private static var logDirectory: URL {
        FileManager.default.urls(for: .libraryDirectory, in: .userDomainMask)[0]
            .appendingPathComponent("Logs/GHMenubar", isDirectory: true)
    }

    private static func filenameStamp() -> String {
        let formatter = DateFormatter()
        formatter.dateFormat = "yyyyMMdd-HHmmss"
        return formatter.string(from: Date())
    }

    private static func seconds(from start: DispatchTime, to end: DispatchTime) -> TimeInterval {
        Double(end.uptimeNanoseconds &- start.uptimeNanoseconds) / 1_000_000_000
    }
}
