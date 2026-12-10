import type {
  Action,
  Involvement,
  Kind,
  QueryEdit,
  QueryEditorView,
} from "../../shared/core";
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

const KINDS = [
  { value: "pullRequest", label: "Pull Request" },
  { value: "issue", label: "Issue" },
] satisfies { value: Kind; label: string }[];

const INVOLVEMENTS = [
  { value: "reviewRequested", label: "レビュー依頼されている" },
  { value: "authored", label: "自分が作成した" },
  { value: "assigned", label: "アサインされている" },
  { value: "mentioned", label: "メンションされている" },
  { value: null, label: "指定なし" },
] satisfies { value: Involvement | null; label: string }[];

const FieldLabel = ({ children }: { children: string }) => (
  <span className="text-micro text-ink-secondary block px-0.5 font-medium">
    {children}
  </span>
);

/**
 * クエリ設定ダイアログの中身。上ラベル・左揃えのコンパクトな2カラム配置で、
 * 「フォームで編集」と「検索式を直接編集」をセグメントコントロールで切り替える
 */
export const QueryEditor = ({ view, onAction }: QueryEditorProps) => {
  const { copied, copy } = useCopyFeedback();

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
          {/* 基本情報: 名前＋(ホスト・チャンネル) */}
          <div className="space-y-3">
            <div className="space-y-1">
              <FieldLabel>名前</FieldLabel>
              <TextField
                label="名前"
                onChange={(name) => edit({ type: "name", name })}
                placeholder="例: レビュー待ち・障害対応"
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
                  <FieldLabel>ホスト</FieldLabel>
                  <PopupButton
                    fullWidth
                    label="ホスト"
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
                <FieldLabel>チャンネル</FieldLabel>
                <PopupButton
                  fullWidth
                  label="チャンネル"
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

          {/* 検索条件＋モード切替セグメント */}
          <div className="space-y-3">
            <div className="flex items-center justify-between gap-2">
              <span className="text-meta text-ink font-semibold">検索条件</span>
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
                  フォームで編集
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
                  検索式を直接編集
                </button>
              </div>
            </div>

            {condition.type === "form" ? (
              <div className="space-y-2.5">
                <div className="grid grid-cols-2 gap-2.5">
                  <div className="space-y-1">
                    <FieldLabel>種別</FieldLabel>
                    <PopupButton
                      fullWidth
                      label="種別"
                      onChange={(kind) => edit({ type: "kind", kind })}
                      options={KINDS}
                      value={condition.kind}
                    />
                  </div>
                  <div className="space-y-1">
                    <FieldLabel>対象</FieldLabel>
                    <PopupButton
                      fullWidth
                      label="対象"
                      onChange={(involvement) =>
                        edit({ type: "involvement", involvement })
                      }
                      options={INVOLVEMENTS}
                      value={condition.involvement}
                    />
                  </div>
                </div>
                <div className="space-y-1">
                  <FieldLabel>リポジトリ</FieldLabel>
                  <TextField
                    label="リポジトリ"
                    onChange={(repo) => edit({ type: "repo", repo })}
                    placeholder="owner/name または org:name"
                    value={condition.repo}
                  />
                </div>
                <div className="grid grid-cols-2 gap-2.5">
                  <div className="space-y-1">
                    <FieldLabel>ラベル</FieldLabel>
                    <TextField
                      label="ラベル"
                      onChange={(text) => edit({ type: "includeLabels", text })}
                      placeholder="カンマ区切り(例: bug, urgent)"
                      value={condition.includeLabelsText}
                    />
                  </div>
                  <div className="space-y-1">
                    <FieldLabel>除外ラベル</FieldLabel>
                    <TextField
                      label="除外ラベル"
                      onChange={(text) => edit({ type: "excludeLabels", text })}
                      placeholder="カンマ区切り"
                      value={condition.excludeLabelsText}
                    />
                  </div>
                </div>
                {/* 組み上がった検索式プレビュー＋コピーボタン */}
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
                    title="検索式をコピー"
                    type="button"
                  >
                    <SymbolIcon
                      name={copied ? "checkmark" : "doc.on.doc"}
                      size={10}
                    />
                    <span>{copied ? "済" : "コピー"}</span>
                  </button>
                </div>
              </div>
            ) : (
              <div className="space-y-1.5">
                <TextField
                  label="検索式"
                  monospace
                  multiline
                  onChange={(text) => edit({ type: "searchQuery", text })}
                  placeholder="is:open is:pr review-requested:@me"
                  rows={4}
                  value={condition.searchQuery}
                />
                <p className="text-micro text-ink-tertiary m-0 px-0.5">
                  GitHubの検索構文を利用できます(例:{" "}
                  <span className="font-mono">
                    is:open is:pr review-requested:@me label:need_review
                  </span>
                  )
                </p>
                {condition.formUnavailableHint && (
                  <p className="text-micro text-caution m-0 px-0.5">
                    この検索式はフォームで表現できないため、詳細モードでのみ編集できます
                  </p>
                )}
              </div>
            )}
          </div>
        </div>
      </ScrollArea>

      {/* フッタ */}
      <div className="bg-tint border-separator flex shrink-0 items-center justify-between gap-2 border-t px-4 py-2.5">
        <DeleteConfirmButton
          help="このクエリを削除"
          onConfirm={() => onAction({ type: "deleteQuery" })}
        />
        <PushButton isDefault onClick={() => onAction({ type: "closeDialog" })}>
          完了
        </PushButton>
      </div>
    </div>
  );
};
