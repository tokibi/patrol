import type {
  Action,
  Involvement,
  Kind,
  QueryEdit,
  QueryEditorView,
} from "../../shared/core";
import type { Messages } from "../../shared/i18n";
import { useMessages } from "../../shared/i18n";
import { cx } from "../../shared/ui/cx";
import { DeleteConfirmButton } from "../../shared/ui/destructive-button";
import { PopupButton } from "../../shared/ui/popup-button";
import { PushButton } from "../../shared/ui/push-button";
import { ScrollArea } from "../../shared/ui/scroll-area";
import { SymbolIcon } from "../../shared/ui/symbol-icon";
import { TextField } from "../../shared/ui/text-field";
import { useCopyFeedback } from "../../shared/ui/use-copy";

interface QueryEditorProps {
  view: QueryEditorView;
  onAction: (action: Action) => void;
}

const kindOptions = (t: Messages): { value: Kind; label: string }[] => [
  { value: "pullRequest", label: t.common.pullRequest },
  { value: "issue", label: t.common.issue },
];

const involvementOptions = (
  t: Messages
): { value: Involvement | null; label: string }[] => [
  {
    value: "reviewRequested",
    label: t.queryEditor.involvements.reviewRequested,
  },
  { value: "authored", label: t.queryEditor.involvements.authored },
  { value: "assigned", label: t.queryEditor.involvements.assigned },
  { value: "mentioned", label: t.queryEditor.involvements.mentioned },
  { value: null, label: t.queryEditor.involvements.none },
];

const FieldLabel = ({ children }: { children: string }) => (
  <span className="text-micro text-ink-secondary block px-0.5 font-medium">
    {children}
  </span>
);

/**
 * The content of the query settings dialog. A compact two-column layout with labels above and left-aligned,
 * switching between "フォームで編集" and "検索式を直接編集" with a segmented control
 */
export const QueryEditor = ({ view, onAction }: QueryEditorProps) => {
  const { copied, copy } = useCopyFeedback();
  const messages = useMessages();
  const t = messages.queryEditor;

  const edit = (change: QueryEdit) =>
    onAction({ type: "editQuery", edit: change });
  const { condition } = view;
  const isForm = condition.type === "form";

  const copyQuery = () => {
    if (condition.type === "form") {
      copy(condition.searchQuery);
    }
  };

  return (
    <div className="flex min-h-0 flex-1 flex-col">
      <ScrollArea>
        <div className="space-y-4 p-4">
          {/* Basic info: name + (host, channel) */}
          <div className="space-y-3">
            <div className="space-y-1">
              <FieldLabel>{t.name}</FieldLabel>
              <TextField
                label={t.name}
                onChange={(name) => edit({ type: "name", name })}
                placeholder={t.namePlaceholder}
                value={view.name}
              />
            </div>
            <div
              className={cx(
                "grid gap-2.5",
                view.hosts ? "grid-cols-2" : "grid-cols-1"
              )}
            >
              {view.hosts && (
                <div className="space-y-1">
                  <FieldLabel>{t.host}</FieldLabel>
                  <PopupButton
                    fullWidth
                    label={t.host}
                    onChange={(hostId) => edit({ type: "host", hostId })}
                    options={view.hosts.map((host) => ({
                      value: host.value,
                      label: host.hostname,
                    }))}
                    value={view.hostId}
                  />
                </div>
              )}
              <div className="space-y-1">
                <FieldLabel>{t.channel}</FieldLabel>
                <PopupButton
                  fullWidth
                  label={t.channel}
                  onChange={(channelId) => edit({ type: "channel", channelId })}
                  options={view.channels.map((channel) => ({
                    value: channel.id,
                    label: channel.name,
                  }))}
                  value={view.channelId}
                />
              </div>
            </div>
          </div>

          <div className="bg-separator h-px" />

          {/* Search conditions + mode switch segment */}
          <div className="space-y-3">
            <div className="flex items-center justify-between gap-2">
              <span className="text-meta text-ink font-semibold">
                {t.searchCriteria}
              </span>
              <div className="bg-chip rounded-button inline-flex p-0.5">
                <button
                  aria-pressed={isForm}
                  className={cx(
                    "rounded-control text-micro px-2.5 py-[3px] font-medium transition-all duration-150",
                    isForm
                      ? "bg-selected text-ink shadow-pill"
                      : "text-ink-secondary hover:text-ink"
                  )}
                  onClick={() => {
                    if (!isForm) {
                      edit({ type: "mode", mode: "form" });
                    }
                  }}
                  type="button"
                >
                  {t.modeForm}
                </button>
                <button
                  aria-pressed={!isForm}
                  className={cx(
                    "rounded-control text-micro px-2.5 py-[3px] font-medium transition-all duration-150",
                    isForm
                      ? "text-ink-secondary hover:text-ink"
                      : "bg-selected text-ink shadow-pill"
                  )}
                  onClick={() => {
                    if (isForm) {
                      edit({ type: "mode", mode: "raw" });
                    }
                  }}
                  type="button"
                >
                  {t.modeRaw}
                </button>
              </div>
            </div>

            {condition.type === "form" ? (
              <div className="space-y-2.5">
                <div className="grid grid-cols-2 gap-2.5">
                  <div className="space-y-1">
                    <FieldLabel>{t.kind}</FieldLabel>
                    <PopupButton
                      fullWidth
                      label={t.kind}
                      onChange={(kind) => edit({ type: "kind", kind })}
                      options={kindOptions(messages)}
                      value={condition.kind}
                    />
                  </div>
                  <div className="space-y-1">
                    <FieldLabel>{t.involvement}</FieldLabel>
                    <PopupButton
                      fullWidth
                      label={t.involvement}
                      onChange={(involvement) =>
                        edit({ type: "involvement", involvement })
                      }
                      options={involvementOptions(messages)}
                      value={condition.involvement}
                    />
                  </div>
                </div>
                <div className="space-y-1">
                  <FieldLabel>{t.repository}</FieldLabel>
                  <TextField
                    label={t.repository}
                    onChange={(repo) => edit({ type: "repo", repo })}
                    placeholder={t.repositoryPlaceholder}
                    value={condition.repo}
                  />
                </div>
                <div className="grid grid-cols-2 gap-2.5">
                  <div className="space-y-1">
                    <FieldLabel>{t.labels}</FieldLabel>
                    <TextField
                      label={t.labels}
                      onChange={(text) => edit({ type: "includeLabels", text })}
                      placeholder={t.labelsPlaceholder}
                      value={condition.includeLabelsText}
                    />
                  </div>
                  <div className="space-y-1">
                    <FieldLabel>{t.excludeLabels}</FieldLabel>
                    <TextField
                      label={t.excludeLabels}
                      onChange={(text) => edit({ type: "excludeLabels", text })}
                      placeholder={t.excludeLabelsPlaceholder}
                      value={condition.excludeLabelsText}
                    />
                  </div>
                </div>
                {/* Assembled search query preview + copy button */}
                <div
                  className="bg-tint border-separator rounded-button flex items-center gap-2 border px-2.5 py-2"
                  title={condition.searchQuery}
                >
                  <span className="text-micro text-ink-secondary min-w-0 flex-1 truncate font-mono">
                    {condition.searchQuery}
                  </span>
                  <button
                    className={cx(
                      "bg-panel shadow-button rounded-control hover:bg-hover text-micro inline-flex shrink-0 items-center gap-1 px-2 py-0.5 transition-colors duration-150",
                      copied ? "text-positive" : "text-ink-secondary"
                    )}
                    onClick={copyQuery}
                    title={t.copySearchQuery}
                    type="button"
                  >
                    <SymbolIcon
                      name={copied ? "checkmark" : "doc.on.doc"}
                      size={10}
                    />
                    <span>{copied ? t.copied : t.copy}</span>
                  </button>
                </div>
              </div>
            ) : (
              <div className="space-y-1.5">
                <TextField
                  label={t.searchQuery}
                  monospace
                  multiline
                  onChange={(text) => edit({ type: "searchQuery", text })}
                  placeholder="is:open is:pr review-requested:@me"
                  rows={4}
                  value={condition.searchQuery}
                />
                <p className="text-micro text-ink-tertiary m-0 px-0.5">
                  {t.searchHintBefore}
                  <span className="font-mono">
                    is:open is:pr review-requested:@me label:need_review
                  </span>
                  {t.searchHintAfter}
                </p>
                {condition.formUnavailableHint && (
                  <p className="text-micro text-caution m-0 px-0.5">
                    {t.formUnavailableHint}
                  </p>
                )}
              </div>
            )}
          </div>
        </div>
      </ScrollArea>

      {/* Footer */}
      <div className="bg-tint border-separator flex shrink-0 items-center justify-between gap-2 border-t px-4 py-2.5">
        <DeleteConfirmButton
          help={t.deleteQuery}
          onConfirm={() => onAction({ type: "deleteQuery" })}
        />
        <PushButton isDefault onClick={() => onAction({ type: "closeDialog" })}>
          {messages.common.done}
        </PushButton>
      </div>
    </div>
  );
};
