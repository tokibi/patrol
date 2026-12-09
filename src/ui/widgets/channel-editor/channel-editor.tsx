import type { Action, ChannelEdit, ChannelEditorView } from "../../shared/core";
import {
  DeleteConfirmButton,
  DestructiveButton,
} from "../../shared/ui/destructive-button";
import { FormBody, FormRow, FormSection } from "../../shared/ui/form";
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

/**
 * チャンネル設定ダイアログの中身(Swift版の `InlineChannelEditor`)。
 * 値と削除の段階はコアが持つ。2回押す削除の確認だけがUIの状態
 */
export const ChannelEditor = ({ view, onAction }: ChannelEditorProps) => {
  const edit = (change: ChannelEdit) =>
    onAction({ type: "editChannel", edit: change });
  const toggle = (
    label: string,
    enabled: boolean,
    type:
      | "showsInMenuBar"
      | "notifyOnNewMatch"
      | "notifyOnCiChange"
      | "notifyOnReviewDecision"
      | "notifyOnNewComment"
  ) => (
    <FormRow label={label}>
      <Switch
        checked={enabled}
        label={label}
        onChange={(next) => edit({ type, enabled: next })}
      />
    </FormRow>
  );

  return (
    <div className="flex h-full flex-col">
      <ScrollArea startAtEnd>
        <FormBody>
          <FormSection>
            <FormRow label="名前">
              <TextField
                label="名前"
                onChange={(name) => edit({ type: "name", name })}
                value={view.name}
              />
            </FormRow>
            <FormRow label="アイコン" top>
              <SymbolPalette
                onSelect={(symbol) => edit({ type: "symbol", symbol })}
                selected={view.symbol}
                symbols={view.symbolPalette}
              />
            </FormRow>
            {toggle(
              "メニューバーに表示",
              view.showsInMenuBar,
              "showsInMenuBar"
            )}
            {toggle(
              "新しくマッチしたら通知",
              view.notifyOnNewMatch,
              "notifyOnNewMatch"
            )}
            {toggle(
              "チェック失敗・回復で通知",
              view.notifyOnCiChange,
              "notifyOnCiChange"
            )}
            {toggle(
              "承認・要修正で通知",
              view.notifyOnReviewDecision,
              "notifyOnReviewDecision"
            )}
            {toggle(
              "新しいコメントで通知",
              view.notifyOnNewComment,
              "notifyOnNewComment"
            )}
          </FormSection>
        </FormBody>
      </ScrollArea>
      <div className="text-body flex shrink-0 items-center gap-2 p-3">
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
        {/* 「削除...」の文字(カプセルの内側余白8)とFormのカード左端に揃える */}
        <span className="text-ink-secondary pl-2 whitespace-nowrap">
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
