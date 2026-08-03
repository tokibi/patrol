import Core
import SwiftUI

/// チャンネルバー: フィードとアクティビティの上を占めるchrome帯の見出し行。
/// カードの外(外周)に置くことで、下の2ペインがまとめてこのチャンネルにスコープされて
/// いることを示す。活動列が開いている時は、左半分=フィード列の見出し(チャンネル名)、
/// 右半分=アクティビティ列の見出し(「アクティビティ」+開閉トグル)にレイアウトを二分する。
/// 幅はカード内のFeed|Activityと厳密に揃える(feedWidth・activityWidthはPanelViewから受ける)。
/// 高さbarHeightはサイドバー見出しと揃える(上端の帯を1本に)。
struct ChannelBar: View {
    let channel: ChannelConfig?
    let feedWidth: CGFloat
    let activityVisible: Bool
    let activityWidth: CGFloat
    let onToggleActivity: () -> Void

    var body: some View {
        HStack(spacing: 0) {
            channelHeader
                .frame(width: activityVisible ? feedWidth : nil, alignment: .leading)
            if activityVisible {
                // カード内 Feed|Activity の Divider(1pt)と等幅の隙間で列境界を揃える
                Color.clear.frame(width: 1)
                activityHeader
                    .frame(width: activityWidth, alignment: .leading)
            }
        }
        .frame(height: Metrics.barHeight)
    }

    /// 左半分: 選択中チャンネル名(icon + name)。フィード列の上に置く見出し。
    /// 単独表示(アクティビティ非表示)時は右端に開閉トグルも同居し、フルバーの
    /// レイアウトになる
    private var channelHeader: some View {
        HStack(spacing: 6) {
            Image(systemName: channel?.symbolName ?? ChannelConfig.defaultSymbolName)
                .font(.barIcon)
                .foregroundStyle(Color.textSecondary)
            Text(channel?.name ?? "—")
                .font(.channelTitle)
                .foregroundStyle(Color.textPrimary)
                .lineLimit(1)
            Spacer(minLength: 4)
            if !activityVisible {
                ActivityToggleButton(isOn: false, action: onToggleActivity)
            }
        }
        .padding(.horizontal, Metrics.headerInset)
    }

    /// 右半分: アクティビティ列の見出し(「アクティビティ」+開閉トグル)。
    /// activityVisibleのときだけ出す
    private var activityHeader: some View {
        HStack(spacing: 6) {
            Text("アクティビティ")
                .font(.heading)
                .foregroundStyle(Color.textSecondary)
            Spacer(minLength: 4)
            ActivityToggleButton(isOn: true, action: onToggleActivity)
        }
        .padding(.horizontal, Metrics.headerInset)
    }
}

/// アクティビティ(右ペイン)の開閉ボタン。表示状態は濃淡で示す(表示中=濃、非表示=淡)。
private struct ActivityToggleButton: View {
    let isOn: Bool
    let action: () -> Void

    @State private var isHovering = false

    var body: some View {
        Button(action: action) {
            Image(systemName: "sidebar.right")
                .font(.barIcon)
                .foregroundStyle(isOn ? AnyShapeStyle(Color.textSecondary) : AnyShapeStyle(Color.textTertiary))
                .frame(width: 22, height: 22)
                .contentShape(RoundedRectangle(cornerRadius: Radius.control))
        }
        .buttonStyle(.plain)
        .background(
            isHovering ? Color.rowHoverFill : Color.clear,
            in: RoundedRectangle(cornerRadius: Radius.control)
        )
        .onHover { isHovering = $0 }
        .help(isOn ? "アクティビティを隠す" : "アクティビティを表示")
    }
}
