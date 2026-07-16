import SwiftUI
import Core

struct PopoverView: View {
    let state: AppState

    @Environment(\.openSettings) private var openSettings

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            header
            Divider()
            HStack(alignment: .top, spacing: 0) {
                prColumn
                Divider()
                issueColumn
                Divider()
                notificationColumn
            }
            // MenuBarExtra(.window)ではScrollViewの理想高さが0になるため固定高さが必要
            .frame(height: 440)
            Divider()
            footer
        }
        .frame(width: 760)
    }

    // MARK: - Columns

    private var prColumn: some View {
        column {
            Section {
                prRows(state.snapshot?.reviewRequested ?? [])
            } header: {
                sectionHeader("レビュー依頼", count: state.snapshot?.reviewRequested.count)
            }
            Section {
                prRows(state.snapshot?.myPRs ?? [])
            } header: {
                sectionHeader(
                    "自分のPR",
                    count: state.snapshot?.myPRs.count,
                    showWarning: state.hasCIFailure
                )
            }
        }
    }

    private var issueColumn: some View {
        column {
            Section {
                let issues = state.snapshot?.assignedIssues ?? []
                if issues.isEmpty {
                    emptyRow
                } else {
                    ForEach(issues) { issue in
                        row(url: issue.url) {
                            Text("\(issue.repository)#\(issue.number) \(issue.title)")
                                .lineLimit(2)
                        }
                    }
                }
            } header: {
                sectionHeader("アサインissue", count: state.snapshot?.assignedIssues.count)
            }
        }
    }

    private var notificationColumn: some View {
        column {
            Section {
                let items = state.snapshot?.notifications ?? []
                if items.isEmpty {
                    emptyRow
                } else {
                    ForEach(items) { item in
                        row(url: item.webURL) {
                            VStack(alignment: .leading, spacing: 1) {
                                Text(item.title)
                                    .lineLimit(2)
                                Text("\(item.repository) · \(item.reason)")
                                    .font(.caption)
                                    .foregroundStyle(.secondary)
                            }
                        }
                    }
                }
            } header: {
                sectionHeader("通知", count: state.snapshot?.notifications.count)
            }
        }
    }

    private func column(@ViewBuilder content: () -> some View) -> some View {
        ScrollView {
            LazyVStack(alignment: .leading, spacing: 6) {
                content()
            }
            .padding(.horizontal, 10)
            .padding(.bottom, 10)
        }
        .frame(maxWidth: .infinity)
    }

    @ViewBuilder
    private func prRows(_ prs: [PullRequest]) -> some View {
        if prs.isEmpty {
            emptyRow
        } else {
            ForEach(prs) { pr in
                row(url: pr.url) {
                    HStack(alignment: .firstTextBaseline, spacing: 4) {
                        ciIcon(pr.ciState)
                        reviewIcon(pr.reviewDecision)
                        Text("\(pr.repository)#\(pr.number) \(pr.title)")
                            .lineLimit(2)
                            .foregroundStyle(pr.isDraft ? .secondary : .primary)
                    }
                }
            }
        }
    }

    // MARK: - Header / Footer

    @ViewBuilder
    private var header: some View {
        VStack(alignment: .leading, spacing: 4) {
            HStack {
                if let lastUpdated = state.lastUpdated {
                    Text("最終更新: \(lastUpdated, format: .relative(presentation: .named))")
                        .font(.caption)
                        .foregroundStyle(.secondary)
                } else {
                    Text("取得中...")
                        .font(.caption)
                        .foregroundStyle(.secondary)
                }
                Spacer()
                if case .networkError = state.status {
                    Text("⚠︎")
                }
            }
            statusWarning
        }
        .padding(.horizontal, 12)
        .padding(.vertical, 8)
    }

    @ViewBuilder
    private var statusWarning: some View {
        switch state.status {
        case let .authError(message):
            Text(message)
                .font(.caption)
                .foregroundStyle(.red)
        case let .rateLimited(until):
            if let until {
                Text("レート制限中(\(until, format: .dateTime.hour().minute())に再開)")
                    .font(.caption)
                    .foregroundStyle(.orange)
            } else {
                Text("レート制限中")
                    .font(.caption)
                    .foregroundStyle(.orange)
            }
        default:
            EmptyView()
        }
    }

    private var footer: some View {
        HStack {
            Button("設定...") {
                openSettings()
                // LSUIElementアプリは非アクティブのままだと設定ウィンドウが背面に開くため明示的に前面化する
                NSApp.activate(ignoringOtherApps: true)
            }
            Spacer()
            Button("終了") {
                NSApplication.shared.terminate(nil)
            }
        }
        .padding(.horizontal, 12)
        .padding(.vertical, 8)
    }

    // MARK: - Building blocks

    private func sectionHeader(_ title: String, count: Int?, showWarning: Bool = false) -> some View {
        HStack(spacing: 4) {
            Text(title)
                .fontWeight(.semibold)
            if let count {
                Text("(\(count))")
            }
            if showWarning {
                Image(systemName: "exclamationmark.triangle.fill")
                    .foregroundStyle(.red)
            }
            Spacer()
        }
        .font(.caption)
        .foregroundStyle(.secondary)
        .padding(.vertical, 4)
    }

    private var emptyRow: some View {
        Text("なし")
            .font(.callout)
            .foregroundStyle(.tertiary)
    }

    private func row(url: URL?, @ViewBuilder content: () -> some View) -> some View {
        Button {
            if let url {
                NSWorkspace.shared.open(url)
            }
        } label: {
            content()
                .frame(maxWidth: .infinity, alignment: .leading)
                .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
    }

    @ViewBuilder
    private func ciIcon(_ ciState: PullRequest.CIState) -> some View {
        switch ciState {
        case .success:
            Image(systemName: "checkmark.circle.fill").foregroundStyle(.green)
        case .failure, .error:
            Image(systemName: "xmark.circle.fill").foregroundStyle(.red)
        case .pending, .expected:
            Image(systemName: "clock.fill").foregroundStyle(.yellow)
        case .none:
            EmptyView()
        }
    }

    @ViewBuilder
    private func reviewIcon(_ decision: PullRequest.ReviewDecision) -> some View {
        switch decision {
        case .approved:
            Image(systemName: "person.crop.circle.badge.checkmark").foregroundStyle(.green)
        case .changesRequested:
            Image(systemName: "person.crop.circle.badge.exclamationmark").foregroundStyle(.orange)
        case .reviewRequired, .none:
            EmptyView()
        }
    }
}
