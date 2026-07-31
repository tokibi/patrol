import Core
import SwiftUI

/// チャンネルバー: フィードとアクティビティにまたがる共有バー。選択中チャンネルの名前を掲げ、
/// 下の2ペインがまとめてこのチャンネルにスコープされていることを示す。
/// 名前はchannelTitle — 配下の役割見出し(heading)の一段上をサイズ・ウェイト・明度の三軸で作る。
/// 高さbarHeightはサイドバー見出しと揃える(上端の帯を1本に)。
/// 右端にアクティビティ(右ペイン)の開閉ボタンを置く(スコープ全体の操作なのでバーに属する)
struct ChannelBar: View {
    let channel: ChannelConfig?
    let activityVisible: Bool
    let onToggleActivity: () -> Void

    var body: some View {
        HStack(spacing: 6) {
            Image(systemName: channel?.symbolName ?? ChannelConfig.defaultSymbolName)
                .font(.barIcon)
                .foregroundStyle(Color.textSecondary)
            Text(channel?.name ?? "—")
                .font(.channelTitle)
                .foregroundStyle(Color.textPrimary)
                .lineLimit(1)
            Spacer(minLength: 4)
            ActivityToggleButton(isOn: activityVisible, action: onToggleActivity)
        }
        .padding(.horizontal, Metrics.headerInset)
        .frame(height: Metrics.barHeight)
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
