#!/usr/bin/env swift
// 開発用: 分散通知(NSDistributedNotificationCenter)を1本送る小道具。
// アプリのDEBUGビルドがこの通知を購読している(AppController・FeedView等):
//   com.tokibi.GHMenubar.debug.togglePopover        — パネル開閉
//   com.tokibi.GHMenubar.debug.snapshotPanel [PATH] — パネル内容をPNG保存(objectで保存先)
//   com.tokibi.GHMenubar.debug.toggleFirstChecks    — 先頭check持ちPRの展開トグル
//   com.tokibi.GHMenubar.debug.jumpToQuery [NAME]   — 指定名のクエリへスクロール
//   com.tokibi.GHMenubar.debug.editChannel [NAME]   — 指定名のチャンネル設定ダイアログを開く
//   com.tokibi.GHMenubar.debug.editQuery [NAME]     — 指定名のクエリ設定ダイアログを開く
//   com.tokibi.GHMenubar.debug.moveChannelToTop [NAME] — 指定名のチャンネルを先頭へ移動(ドラッグ相当)
//   com.tokibi.GHMenubar.debug.simulateHang         — ハング再現
// AppleScript(ObjCブリッジ)・python3+PyObjCはmacOSの標準にないため、`swift`実行に一本化
import Foundation

let args = CommandLine.arguments
guard args.count >= 2 else {
    FileHandle.standardError.write(Data("usage: notify.swift NAME [OBJECT]\n".utf8))
    exit(1)
}
DistributedNotificationCenter.default().postNotificationName(
    Notification.Name(args[1]),
    object: args.count > 2 ? args[2] : nil,
    userInfo: nil,
    deliverImmediately: true
)
