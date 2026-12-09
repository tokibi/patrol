import Core
import SwiftUI

/// Feed列の固定ヘッダ: 選択中チャンネルのアイコン+名前を掲げる。
/// アクティビティが非表示の場合のみ右端に開閉トグルを載せる(表示中はActivityView側の
/// ヘッダにトグルが載るため、両方には表示しない)。カードのprimary領域内に置く固定ヘッダで、
/// 下のFeedScrollViewとは色差を持たない(境界は「アクティビティ」の対応する固定ヘッダと
/// 揃った位置関係のみで示される)
struct ChannelNameHeader: View {
    let channel: ChannelConfig?
    /// このチャンネル配下の表示中クエリ数(見出しの右横に "Nクエリ" として表示する)
    let queryCount: Int
    /// 表示中クエリを横断したユニークなアイテム件数(メニューバー badge と同じ算法)
    let itemCount: Int
    let showsActivityToggle: Bool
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
            // チャンネルの粒度サマリ。テキストの厚みで階層をつけて、名前の右横に添える形にする
            Text("\(queryCount)クエリ · \(itemCount)件")
                .font(.annotation)
                .monospacedDigit()
                .foregroundStyle(Color.textTertiary)
                .lineLimit(1)
            Spacer(minLength: 4)
            if showsActivityToggle {
                ActivityToggleButton(isOn: false, action: onToggleActivity)
            }
        }
        .padding(.horizontal, Metrics.headerInset)
        .frame(height: Metrics.barHeight)
    }
}

/// アクティビティ(右ペイン)の開閉ボタン。開閉で見た目を明確に変える(2026-08-03:
/// 以前は `sidebar.right` 一種で濃淡のみの差だったため状態が分かりづらかった)。
/// 表示中=`chevron.left.2`(パネルが右へ畳まれることを、シェブロンが指す先で示唆)、
/// 非表示=`list.bullet.rectangle`(パネルの中に活動履歴が控えている旨を掲げる)
struct ActivityToggleButton: View {
    let isOn: Bool
    let action: () -> Void

    @State private var isHovering = false

    var body: some View {
        Button(action: action) {
            Image(systemName: isOn ? "chevron.left.2" : "list.bullet.rectangle")
                .font(.barIcon)
                .foregroundStyle(Color.textSecondary)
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
