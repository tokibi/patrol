import type { Action, SettingsView } from "../../shared/core";
import {
  FormBody,
  FormFooter,
  FormHeader,
  FormRow,
  FormSection,
} from "../../shared/ui/form";
import { IconButton } from "../../shared/ui/icon-button";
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
 * 設定画面(Swift版の `PanelView.settingsPane` と `GeneralSettingsView`)。カードの全域を置き換える。
 * 設定の値と、ホストの追加の可否、ショートカットの記録は、コアが決める。Escで監視画面に戻る
 */
export const SettingsPane = ({ view, onAction }: SettingsPaneProps) => {
  const close = () => onAction({ type: "closeSettings" });
  useEscape(close, ESCAPE_LAYER.screen);

  return (
    <div className="flex min-w-0 flex-1 flex-col">
      <div className="flex h-[38px] shrink-0 items-center gap-1.5 pt-2 pr-3.5 pb-1.5 pl-2">
        <IconButton
          box={24}
          onClick={close}
          symbol="chevron.left"
          symbolSize={12}
          title="監視画面に戻る"
        />
        <SymbolIcon className="text-ink-secondary" name="gearshape" size={12} />
        <span className="text-body text-ink-secondary font-semibold">設定</span>
      </div>
      {/* 広いウィンドウでラベルとコントロールが離れすぎないよう、設定内容の幅に上限を設ける */}
      <ScrollArea className="w-[560px] max-w-full flex-none self-center">
        <FormBody className="form-settings pt-5">
          <FormSection>
            <FormRow label="ログイン時に自動起動">
              <Switch
                checked={view.launchAtLogin}
                label="ログイン時に自動起動"
                onChange={(enabled) =>
                  onAction({ type: "setLaunchAtLogin", enabled })
                }
              />
            </FormRow>
            <FormRow label="パネルの表示/非表示">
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
                追加したホストはクエリの編集画面で選択できます。ホストを利用するには、gh
                auth login --hostname &lt;ホスト名&gt;
                でトークンを取得してください
              </FormFooter>
            }
            header={<FormHeader title="APIホスト" />}
          >
            {view.hosts.map((host, index) => (
              <HostRows
                host={host}
                index={index}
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
                チャンネルとクエリの設定をYAMLファイルに書き出し、バックアップや別のMacへの移行に利用できます。読み込むと現在のチャンネルとクエリはすべて置き換えられます(APIホストは保持され、ファイルで参照されている未登録のホストのみ追加されます)
              </FormFooter>
            }
            header={<FormHeader title="チャンネルとクエリ" />}
          >
            <FormRow label="設定ファイル(YAML)">
              <span className="min-w-0 flex-1" />
              <PushButton onClick={() => onAction({ type: "exportSettings" })}>
                書き出す…
              </PushButton>
              <PushButton onClick={() => onAction({ type: "importSettings" })}>
                読み込む…
              </PushButton>
            </FormRow>
          </FormSection>
        </FormBody>
      </ScrollArea>
    </div>
  );
};
