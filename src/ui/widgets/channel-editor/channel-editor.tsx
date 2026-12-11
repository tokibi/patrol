import type { Action, ChannelEdit, ChannelEditorView } from "../../shared/core";
import { useMessages } from "../../shared/i18n";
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

/** The list of notification toggles. The copy is the key of the same name in the catalog */
const NOTIFY_KEYS = [
  "notifyOnNewMatch",
  "notifyOnCiChange",
  "notifyOnReviewDecision",
  "notifyOnNewComment",
] as const;

/**
 * The content of the channel settings dialog. Made of three blocks: name + menu bar display, a full-width eight-column icon palette,
 * and a group of notification toggles with supplements
 */
export const ChannelEditor = ({ view, onAction }: ChannelEditorProps) => {
  const messages = useMessages();
  const t = messages.channelEditor;
  const edit = (change: ChannelEdit) =>
    onAction({ type: "editChannel", edit: change });

  return (
    <div className="flex min-h-0 flex-1 flex-col">
      <ScrollArea>
        <div className="space-y-3 px-4 py-3">
          {/* Basic info: channel name + menu bar display */}
          <div className="grid grid-cols-[1fr_auto] items-end gap-3">
            <div className="space-y-1">
              <span className="text-micro text-ink-secondary block px-0.5 font-medium">
                {t.channelName}
              </span>
              <TextField
                label={t.name}
                onChange={(name) => edit({ type: "name", name })}
                placeholder={t.namePlaceholder}
                value={view.name}
              />
            </div>
            <div className="bg-tint border-separator rounded-button flex h-8 items-center gap-2.5 border px-3">
              <span className="text-meta text-ink font-medium whitespace-nowrap">
                {t.showInMenuBar}
              </span>
              <Switch
                checked={view.showsInMenuBar}
                label={t.showInMenuBar}
                onChange={(enabled) =>
                  edit({ type: "showsInMenuBar", enabled })
                }
              />
            </div>
          </div>

          {/* Full-width icon palette */}
          <div className="space-y-1">
            <span className="text-micro text-ink-secondary block px-0.5 font-medium">
              {t.icon}
            </span>
            <SymbolPalette
              onSelect={(symbol) => edit({ type: "symbol", symbol })}
              selected={view.symbol}
              symbols={view.symbolPalette}
            />
          </div>

          {/* Notification settings */}
          <div className="space-y-1">
            <span className="text-micro text-ink-secondary block px-0.5 font-medium">
              {t.notifications}
            </span>
            <div className="bg-tint border-separator divide-separator rounded-surface divide-y border px-3.5">
              {NOTIFY_KEYS.map((key) => (
                <div
                  className="flex items-center justify-between gap-3 py-1.5"
                  key={key}
                >
                  <div className="min-w-0">
                    <div className="text-meta text-ink font-medium">
                      {t[key].label}
                    </div>
                    <div className="text-micro text-ink-tertiary">
                      {t[key].description}
                    </div>
                  </div>
                  <Switch
                    checked={view[key]}
                    label={t[key].label}
                    onChange={(enabled) => edit({ type: key, enabled })}
                  />
                </div>
              ))}
            </div>
          </div>
        </div>
      </ScrollArea>

      {/* Footer */}
      <div className="bg-tint border-separator text-meta flex shrink-0 items-center gap-2 border-t px-4 py-2.5">
        <Footer onAction={onAction} view={view} />
      </div>
    </div>
  );
};

/** Footer for each stage of deletion */
const Footer = ({
  view,
  onAction,
}: {
  view: ChannelEditorView;
  onAction: (action: Action) => void;
}) => {
  const messages = useMessages();
  const t = messages.channelEditor;
  const { delete: stage } = view;
  if (stage.type === "choosingDestination") {
    return (
      <>
        <span className="text-ink-secondary whitespace-nowrap">
          {t.moveQueriesTo(view.memberCount)}
        </span>
        <PopupButton
          bordered
          label={t.destination}
          onChange={(channelId) =>
            onAction({ type: "chooseDeleteDestination", channelId })
          }
          options={[
            { value: null, label: t.chooseDestination },
            ...stage.destinations.map((channel) => ({
              value: channel.id,
              label: channel.name,
            })),
          ]}
          value={stage.selected}
        />
        <span className="min-w-0 flex-1" />
        <PushButton onClick={() => onAction({ type: "cancelChannelDelete" })}>
          {messages.common.cancel}
        </PushButton>
        <DestructiveButton
          disabled={!stage.canConfirm}
          emphasized
          help={
            stage.canConfirm ? t.moveAndDeleteHint : t.chooseDestinationHint
          }
          onClick={() => onAction({ type: "deleteChannel" })}
          title={t.moveAndDelete}
        />
      </>
    );
  }
  return (
    <>
      {stage.type === "direct" ? (
        <DeleteConfirmButton
          help={t.deleteChannel}
          onConfirm={() => onAction({ type: "deleteChannel" })}
        />
      ) : (
        <DestructiveButton
          disabled={!stage.canBegin}
          help={stage.canBegin ? t.beginDeleteHint : t.noDestinationHint}
          onClick={() => onAction({ type: "beginChannelDelete" })}
          title={messages.deleteButton.delete}
        />
      )}
      <span className="min-w-0 flex-1" />
      <PushButton isDefault onClick={() => onAction({ type: "closeDialog" })}>
        {messages.common.done}
      </PushButton>
    </>
  );
};
