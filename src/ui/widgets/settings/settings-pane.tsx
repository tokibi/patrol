import type { Action, SettingsView } from "../../shared/core";
import {
  FormBody,
  FormFooter,
  FormHeader,
  FormRow,
  FormSection,
} from "../../shared/ui/form";
import { PushButton } from "../../shared/ui/push-button";
import { ScrollArea } from "../../shared/ui/scroll-area";
import { Switch } from "../../shared/ui/switch";
import { SymbolIcon } from "../../shared/ui/symbol-icon";
import { ESCAPE_LAYER, useEscape } from "../../shared/ui/use-escape";
import { AddHostRow } from "./add-host-row";
import { HostRows } from "./host-rows";
import { ShortcutRecorder } from "./shortcut-recorder";

interface SettingsPaneProps {
  view: SettingsView;
  onAction: (action: Action) => void;
}

/**
 * 設定画面。右ワークスペースカードを置き換え、一般・APIホスト・設定ファイルの3セクションを並べる。
 * 設定の値とホスト追加の可否、ショートカットの記録はコアが決める。Escで監視画面に戻る
 */
export const SettingsPane = ({ view, onAction }: SettingsPaneProps) => {
  const close = () => onAction({ type: "closeSettings" });
  useEscape(close, ESCAPE_LAYER.screen);

  return (
    <div className="flex min-h-0 min-w-0 flex-1 flex-col">
      {/* ヘッダー（チャンネル見出しと同じ高さ・太さ） */}
      <header className="border-border flex h-[54px] shrink-0 items-center justify-between gap-3 border-b px-4">
        <div className="flex items-center gap-2">
          <button
            aria-label="監視画面に戻る"
            className="rounded-button text-meta text-ink-secondary hover:bg-hover hover:text-ink inline-flex h-7 items-center gap-1 pr-2.5 pl-1.5 font-medium transition-colors duration-150"
            onClick={close}
            title="監視画面に戻る (Esc)"
            type="button"
          >
            <SymbolIcon name="chevron.left" size={12} weight="medium" />
            <span>戻る</span>
          </button>
          <span className="bg-border h-4 w-px" />
          <span className="bg-chip text-ink rounded-control flex size-[26px] items-center justify-center">
            <SymbolIcon name="gearshape" size={13} />
          </span>
          <span className="text-heading text-ink font-bold tracking-[-0.02em]">
            設定
          </span>
        </div>
        <span className="text-micro text-ink-tertiary inline-flex items-center gap-1">
          <kbd className="bg-chip text-ink-secondary text-caption rounded-nested px-1.5 py-px font-medium">
            Esc
          </kbd>
          <span>で閉じる</span>
        </span>
      </header>

      <ScrollArea>
        <div className="mx-auto w-full max-w-[600px]">
          <FormBody>
            <FormSection header={<FormHeader title="一般" />}>
              <FormRow
                description="macOS の起動時に Patrol を自動で立ち上げます"
                label="ログイン時に自動起動"
              >
                <Switch
                  checked={view.launchAtLogin}
                  label="ログイン時に自動起動"
                  onChange={(enabled) =>
                    onAction({ type: "setLaunchAtLogin", enabled })
                  }
                />
              </FormRow>
              <FormRow
                description="どの画面からでもメニューバーパネルを開閉できます"
                label="パネルの表示 / 非表示"
              >
                <ShortcutRecorder
                  onAction={onAction}
                  recording={view.recordingShortcut}
                  shortcut={view.shortcut}
                />
              </FormRow>
            </FormSection>

            <FormSection
              footer={
                <FormFooter>
                  追加したホストはクエリ設定から選択できます。利用するには{" "}
                  <code className="bg-chip text-ink-secondary rounded-nested px-1.5 py-px font-mono">
                    gh auth login --hostname &lt;ホスト名&gt;
                  </code>{" "}
                  で認証してください。
                </FormFooter>
              }
              header={<FormHeader title="API ホスト" />}
            >
              {view.hosts.map((host) => (
                <HostRows
                  host={host}
                  key={host.id}
                  onAction={onAction}
                  pollIntervalChoices={view.pollIntervalChoices}
                />
              ))}
              <AddHostRow onAction={onAction} view={view.addHost} />
            </FormSection>

            <FormSection
              footer={
                <FormFooter>
                  読み込むと現在のチャンネルとクエリは置き換えられます（登録済みの
                  API ホストは保持されます）。
                </FormFooter>
              }
              header={<FormHeader title="チャンネルとクエリ" />}
            >
              <FormRow
                description="バックアップや別の Mac への移行に利用できます"
                label="設定ファイル (YAML)"
              >
                <div className="flex shrink-0 items-center gap-2">
                  <PushButton
                    onClick={() => onAction({ type: "exportSettings" })}
                  >
                    <SymbolIcon name="square.and.arrow.up" size={12} />
                    <span>書き出す…</span>
                  </PushButton>
                  <PushButton
                    onClick={() => onAction({ type: "importSettings" })}
                  >
                    <SymbolIcon name="square.and.arrow.down" size={12} />
                    <span>読み込む…</span>
                  </PushButton>
                </div>
              </FormRow>
            </FormSection>
          </FormBody>
        </div>
      </ScrollArea>
    </div>
  );
};
