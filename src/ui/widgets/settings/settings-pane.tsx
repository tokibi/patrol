import type {
  Action,
  Language,
  SettingsView,
  WindowStyle,
} from "../../shared/core";
import { useMessages } from "../../shared/i18n";
import type { Messages } from "../../shared/i18n";
import {
  FormBody,
  FormFooter,
  FormHeader,
  FormRow,
  FormSection,
} from "../../shared/ui/form";
import { PopupButton } from "../../shared/ui/popup-button";
import { ScrollArea } from "../../shared/ui/scroll-area";
import { Switch } from "../../shared/ui/switch";
import { SymbolIcon } from "../../shared/ui/symbol-icon";
import { ESCAPE_LAYER, useEscape } from "../../shared/ui/use-escape";
import { AddHostRow } from "./add-host-row";
import { HostRows } from "./host-rows";
import { ShortcutRecorder } from "./shortcut-recorder";
import { YamlEditor } from "./yaml-editor";

const languageOptions = (
  t: Messages["settings"]
): { value: Language; label: string }[] => [
  { value: "system", label: t.language.system },
  { value: "en", label: t.language.en },
  { value: "ja", label: t.language.ja },
];

const windowStyleOptions = (
  t: Messages["settings"]
): { value: WindowStyle; label: string }[] => [
  { value: "floating", label: t.windowStyle.floating },
  { value: "standard", label: t.windowStyle.standard },
];

interface SettingsPaneProps {
  view: SettingsView;
  onAction: (action: Action) => void;
}

/**
 * The settings screen. Replaces the right workspace card and lays out three sections: general, API hosts and settings file.
 * The core decides the settings values, whether a host can be added, and the shortcut recording. Esc returns to the watch screen
 */
export const SettingsPane = ({ view, onAction }: SettingsPaneProps) => {
  const t = useMessages().settings;
  const close = () => onAction({ type: "closeSettings" });
  useEscape(close, ESCAPE_LAYER.screen);

  return (
    <div className="flex min-h-0 min-w-0 flex-1 flex-col">
      {/* Header (same height and weight as the channel header) */}
      <header className="border-border h-header flex shrink-0 items-center justify-between gap-3 border-b px-4">
        <div className="flex items-center gap-2">
          <button
            aria-label={t.backToMain}
            className="rounded-button text-meta text-ink-secondary hover:bg-hover hover:text-ink inline-flex h-7 items-center gap-1 pr-2.5 pl-1.5 font-medium transition-colors duration-150"
            onClick={close}
            title={t.backToMainWithKey}
            type="button"
          >
            <SymbolIcon name="chevron.left" size={12} weight="medium" />
            <span>{t.back}</span>
          </button>
          <span className="bg-border h-4 w-px" />
          <span className="bg-chip text-ink rounded-control flex size-[26px] items-center justify-center">
            <SymbolIcon name="gearshape" size={13} />
          </span>
          <span className="text-heading text-ink tracking-heading font-bold">
            {t.title}
          </span>
        </div>
        <span className="text-micro text-ink-tertiary inline-flex items-center gap-1">
          <kbd className="bg-chip text-ink-secondary text-micro rounded-nested px-1.5 py-px font-medium">
            Esc
          </kbd>
          <span>{t.toClose}</span>
        </span>
      </header>

      <ScrollArea>
        <div className="mx-auto w-full max-w-[600px]">
          <FormBody>
            <FormSection header={<FormHeader title={t.general} />}>
              <FormRow label={t.language.label}>
                <PopupButton
                  bordered
                  label={t.language.label}
                  onChange={(language) =>
                    onAction({ type: "setLanguage", language })
                  }
                  options={languageOptions(t)}
                  value={view.language}
                />
              </FormRow>
              <FormRow
                description={
                  view.windowStyle === "floating"
                    ? t.windowStyle.floatingDescription
                    : t.windowStyle.standardDescription
                }
                label={t.windowStyle.label}
              >
                <PopupButton
                  bordered
                  label={t.windowStyle.label}
                  onChange={(style) =>
                    onAction({ type: "setWindowStyle", style })
                  }
                  options={windowStyleOptions(t)}
                  value={view.windowStyle}
                />
              </FormRow>
              <FormRow
                description={t.launchAtLoginDescription}
                label={t.launchAtLogin}
              >
                <Switch
                  checked={view.launchAtLogin}
                  label={t.launchAtLogin}
                  onChange={(enabled) =>
                    onAction({ type: "setLaunchAtLogin", enabled })
                  }
                />
              </FormRow>
              <FormRow description={t.shortcutDescription} label={t.shortcut}>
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
                  {t.hostsFooterBefore}
                  <code className="bg-chip text-ink-secondary rounded-nested px-1.5 py-px font-mono">
                    {t.hostsFooterCommand}
                  </code>
                  {t.hostsFooterAfter}
                </FormFooter>
              }
              header={<FormHeader title={t.apiHosts} />}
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
              footer={<FormFooter>{t.importFooter}</FormFooter>}
              header={<FormHeader title={t.channelsAndQueries} />}
            >
              <YamlEditor onAction={onAction} view={view.yaml} />
            </FormSection>
          </FormBody>
        </div>
      </ScrollArea>
    </div>
  );
};
