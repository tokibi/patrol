import SwiftUI
import Core

struct PopoverView: View {
    let state: AppState

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            header
            Divider()
            ScrollView {
                VStack(alignment: .leading, spacing: 12) {
                    prSection(title: "レビュー依頼", prs: state.snapshot?.reviewRequested ?? [])
                    prSection(title: "自分のPR", prs: state.snapshot?.myPRs ?? [])
                    issueSection(title: "アサインissue", issues: state.snapshot?.assignedIssues ?? [])
                    notificationSection(title: "通知", items: state.snapshot?.notifications ?? [])
                }
                .padding(12)
                .frame(maxWidth: .infinity, alignment: .leading)
            }
            // MenuBarExtra(.window)はコンテンツの理想サイズでウィンドウを決めるが、
            // ScrollViewの理想高さは0になるため、maxHeightではなく固定高さが必要
            .frame(height: 480)
            Divider()
            footer
        }
        .frame(width: 360)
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
            SettingsLink {
                Text("設定...")
            }
            Spacer()
            Button("終了") {
                NSApplication.shared.terminate(nil)
            }
        }
        .padding(.horizontal, 12)
        .padding(.vertical, 8)
    }

    // MARK: - Sections

    @ViewBuilder
    private func prSection(title: String, prs: [PullRequest]) -> some View {
        sectionHeader(title)
        if prs.isEmpty {
            emptyRow
        } else {
            ForEach(prs) { pr in
                row(url: pr.url) {
                    HStack(spacing: 4) {
                        ciIcon(pr.ciState)
                        reviewIcon(pr.reviewDecision)
                        Text("\(pr.repository)#\(pr.number) \(pr.title)")
                            .lineLimit(1)
                            .foregroundStyle(pr.isDraft ? .secondary : .primary)
                    }
                }
            }
        }
    }

    @ViewBuilder
    private func issueSection(title: String, issues: [Issue]) -> some View {
        sectionHeader(title)
        if issues.isEmpty {
            emptyRow
        } else {
            ForEach(issues) { issue in
                row(url: issue.url) {
                    Text("\(issue.repository)#\(issue.number) \(issue.title)")
                        .lineLimit(1)
                }
            }
        }
    }

    @ViewBuilder
    private func notificationSection(title: String, items: [NotificationItem]) -> some View {
        sectionHeader(title)
        if items.isEmpty {
            emptyRow
        } else {
            ForEach(items) { item in
                row(url: item.webURL) {
                    VStack(alignment: .leading, spacing: 1) {
                        Text(item.title)
                            .lineLimit(1)
                        Text("\(item.repository) · \(item.reason)")
                            .font(.caption)
                            .foregroundStyle(.secondary)
                    }
                }
            }
        }
    }

    // MARK: - Building blocks

    private func sectionHeader(_ title: String) -> some View {
        Text(title)
            .font(.caption)
            .fontWeight(.semibold)
            .foregroundStyle(.secondary)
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
