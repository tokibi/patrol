import type { Action, ChannelEdit, ChannelEditorView } from "../../shared/core";
import {
  DeleteConfirmButton,
  DestructiveButton,
} from "../../shared/ui/destructive-button";
import { PopupButton } from "../../shared/ui/popup-button";
import { PushButton } from "../../shared/ui/push-button";
import { ScrollArea } from "../../shared/ui/scroll-area";
import { Switch } from "../../shared/ui/switch";
import { TextField } from "../../shared/ui/text-field";
import { SymbolPalette } from "./symbol-palette";

interface ChannelEditorProps {
  view: ChannelEditorView;
  onAction: (action: Action) => void;
}

const NOTIFY_ITEMS: {
  key:
    | "notifyOnNewMatch"
    | "notifyOnCiChange"
    | "notifyOnReviewDecision"
    | "notifyOnNewComment";
  label: string;
  description: string;
}[] = [
  {
    key: "notifyOnNewMatch",
    label: "新しくマッチしたら通知",
    description: "クエリに新しい PR / Issue が追加されたとき",
  },
  {
    key: "notifyOnCiChange",
    label: "チェック失敗・回復で通知",
    description: "CI の結果が失敗または回復に変わったとき",
  },
  {
    key: "notifyOnReviewDecision",
    label: "承認・要修正で通知",
    description: "レビュー結果が更新されたとき",
  },
  {
    key: "notifyOnNewComment",
    label: "新しいコメントで通知",
    description: "新しいコメントが投稿されたとき",
  },
];

/**
 * チャンネル設定ダイアログの中身。名前＋メニューバー表示、全幅8列のアイコンパレット、
 * 補足付きの通知トグル群の3ブロックで構成する
 */
export const ChannelEditor = ({ view, onAction }: ChannelEditorProps) => {
  const edit = (change: ChannelEdit) =>
    onAction({ type: "editChannel", edit: change });

  return (
    <div className="flex min-h-0 flex-1 flex-col">
      <ScrollArea>
        <div className="space-y-3 px-4 py-3">
          {/* 基本情報: チャンネル名 + メニューバー表示 */}
          <div className="grid grid-cols-[1fr_auto] items-end gap-3">
            <div className="space-y-1">
              <span className="text-micro text-ink-secondary block px-0.5 font-medium">
                チャンネル名
              </span>
              <TextField
                label="名前"
                onChange={(name) => edit({ type: "name", name })}
                placeholder="例: プロダクト開発"
                value={view.name}
              />
            </div>
            <div className="bg-tint border-separator rounded-button flex h-8 items-center gap-2.5 border px-3">
              <span className="text-meta text-ink font-medium whitespace-nowrap">
                メニューバーに表示
              </span>
              <Switch
                checked={view.showsInMenuBar}
                label="メニューバーに表示"
                onChange={(enabled) =>
                  edit({ type: "showsInMenuBar", enabled })
                }
              />
            </div>
          </div>

          {/* 全幅アイコンパレット */}
          <div className="space-y-1">
            <span className="text-micro text-ink-secondary block px-0.5 font-medium">
              アイコン
            </span>
            <SymbolPalette
              onSelect={(symbol) => edit({ type: "symbol", symbol })}
              selected={view.symbol}
              symbols={view.symbolPalette}
            />
          </div>

          {/* 通知設定 */}
          <div className="space-y-1">
            <span className="text-micro text-ink-secondary block px-0.5 font-medium">
              通知
            </span>
            <div className="bg-tint border-separator divide-separator rounded-surface divide-y border px-3.5">
              {NOTIFY_ITEMS.map(({ key, label, description }) => (
                <div
                  className="flex items-center justify-between gap-3 py-1.5"
                  key={key}
                >
                  <div className="min-w-0">
                    <div className="text-meta text-ink font-medium">
                      {label}
                    </div>
                    <div className="text-micro text-ink-tertiary">
                      {description}
                    </div>
                  </div>
                  <Switch
                    checked={view[key]}
                    label={label}
                    onChange={(enabled) => edit({ type: key, enabled })}
                  />
                </div>
              ))}
            </div>
          </div>
        </div>
      </ScrollArea>

      {/* フッタ */}
      <div className="bg-tint border-separator text-meta flex shrink-0 items-center gap-2 border-t px-4 py-2.5">
        <Footer onAction={onAction} view={view} />
      </div>
    </div>
  );
};

/** 削除の段階ごとのフッタ */
const Footer = ({
  view,
  onAction,
}: {
  view: ChannelEditorView;
  onAction: (action: Action) => void;
}) => {
  const { delete: stage } = view;
  if (stage.type === "choosingDestination") {
    return (
      <>
        <span className="text-ink-secondary whitespace-nowrap">
          クエリ{view.memberCount}件の移動先
        </span>
        <PopupButton
          bordered
          label="移動先"
          onChange={(channelId) =>
            onAction({ type: "chooseDeleteDestination", channelId })
          }
          options={[
            { value: null, label: "選択してください" },
            ...stage.destinations.map((channel) => ({
              value: channel.id,
              label: channel.name,
            })),
          ]}
          value={stage.selected}
        />
        <span className="min-w-0 flex-1" />
        <PushButton onClick={() => onAction({ type: "cancelChannelDelete" })}>
          キャンセル
        </PushButton>
        <DestructiveButton
          disabled={!stage.canConfirm}
          emphasized
          help={
            stage.canConfirm
              ? "所属クエリを移動してから、このチャンネルを削除"
              : "移動先を選択すると削除できます"
          }
          onClick={() => onAction({ type: "deleteChannel" })}
          title="移動して削除"
        />
      </>
    );
  }
  return (
    <>
      {stage.type === "direct" ? (
        <DeleteConfirmButton
          help="このチャンネルを削除"
          onConfirm={() => onAction({ type: "deleteChannel" })}
        />
      ) : (
        <DestructiveButton
          disabled={!stage.canBegin}
          help={
            stage.canBegin
              ? "このチャンネルを削除(所属クエリは移動先を選択して移動します)"
              : "所属クエリの移動先にできるチャンネルがないため削除できません"
          }
          onClick={() => onAction({ type: "beginChannelDelete" })}
          title="削除..."
        />
      )}
      <span className="min-w-0 flex-1" />
      <PushButton isDefault onClick={() => onAction({ type: "closeDialog" })}>
        完了
      </PushButton>
    </>
  );
};
