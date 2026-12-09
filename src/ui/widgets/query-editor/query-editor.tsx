import type {
  Action,
  Involvement,
  Kind,
  QueryEdit,
  QueryEditorView,
} from "../../shared/core";
import { DeleteConfirmButton } from "../../shared/ui/destructive-button";
import {
  FormBody,
  FormFooter,
  FormHeader,
  FormRow,
  FormSection,
} from "../../shared/ui/form";
import { PopupButton } from "../../shared/ui/popup-button";
import { PushButton } from "../../shared/ui/push-button";
import { ScrollArea } from "../../shared/ui/scroll-area";
import { TextField } from "../../shared/ui/text-field";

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

/**
 * クエリ設定ダイアログの中身(Swift版の `QueryEditorView`)。名前・取得元・所属と、条件(フォームか検索式の直書き)。
 * 値はすべてコアが持ち、欄の変更は `editQuery` で渡す。組み上がった検索式はコアが作ったものを出す
 */
export const QueryEditor = ({ view, onAction }: QueryEditorProps) => {
  const edit = (change: QueryEdit) =>
    onAction({ type: "editQuery", edit: change });
  const { condition } = view;
  const isForm = condition.type === "form";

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
            {view.hosts && (
              <FormRow label="ホスト">
                <PopupButton
                  label="ホスト"
                  onChange={(hostId) => edit({ type: "host", hostId })}
                  options={view.hosts.map((host) => ({
                    value: host.value,
                    label: host.hostname,
                  }))}
                  value={view.hostId}
                />
              </FormRow>
            )}
            <FormRow label="チャンネル">
              <PopupButton
                label="チャンネル"
                onChange={(channelId) => edit({ type: "channel", channelId })}
                options={view.channels.map((channel) => ({
                  value: channel.id,
                  label: channel.name,
                }))}
                value={view.channelId}
              />
            </FormRow>
          </FormSection>
          <FormSection
            emptyFooter={isForm}
            footer={
              condition.type === "raw" && (
                <FormFooter>
                  <div>
                    GitHubの検索構文を利用できます(例: is:open is:pr
                    review-requested:@me label:need_review)
                  </div>
                  {condition.formUnavailableHint && (
                    <div className="text-caution mt-0.5">
                      この検索式はフォームで表現できないため、詳細モードでのみ編集できます
                    </div>
                  )}
                </FormFooter>
              )
            }
            header={
              <FormHeader title="条件">
                <button
                  className="font-semibold hover:underline"
                  onClick={() =>
                    edit({ type: "mode", mode: isForm ? "raw" : "form" })
                  }
                  type="button"
                >
                  {isForm ? "検索式を直接編集" : "フォームで編集"}
                </button>
              </FormHeader>
            }
          >
            {condition.type === "form" ? (
              <>
                <FormRow label="種別">
                  <PopupButton
                    label="種別"
                    onChange={(kind) => edit({ type: "kind", kind })}
                    options={KINDS}
                    value={condition.kind}
                  />
                </FormRow>
                <FormRow label="対象">
                  <PopupButton
                    label="対象"
                    onChange={(involvement) =>
                      edit({ type: "involvement", involvement })
                    }
                    options={INVOLVEMENTS}
                    value={condition.involvement}
                  />
                </FormRow>
                <FormRow label="ラベル">
                  <TextField
                    label="ラベル"
                    onChange={(text) => edit({ type: "includeLabels", text })}
                    placeholder="カンマ区切り(例: bug, need_review)"
                    value={condition.includeLabelsText}
                  />
                </FormRow>
                <FormRow label="除外ラベル">
                  <TextField
                    label="除外ラベル"
                    onChange={(text) => edit({ type: "excludeLabels", text })}
                    placeholder="カンマ区切り"
                    value={condition.excludeLabelsText}
                  />
                </FormRow>
                <FormRow label="リポジトリ">
                  <TextField
                    label="リポジトリ"
                    onChange={(repo) => edit({ type: "repo", repo })}
                    placeholder="owner/name または org:name"
                    value={condition.repo}
                  />
                </FormRow>
              </>
            ) : (
              <FormRow label="検索式">
                <TextField
                  label="検索式"
                  monospace
                  onChange={(text) => edit({ type: "searchQuery", text })}
                  value={condition.searchQuery}
                />
              </FormRow>
            )}
          </FormSection>
        </FormBody>
      </ScrollArea>
      {condition.type === "form" && (
        // 組み上がった検索式はこのダイアログの成果物なので、スクロールの外のフッタの直上に固定する
        <div className="shrink-0 px-5">
          <div
            className="bg-chip text-micro text-ink-secondary rounded-nested line-clamp-2 px-2 py-1.5 font-mono [overflow-wrap:anywhere]"
            title={condition.searchQuery}
          >
            {condition.searchQuery}
          </div>
        </div>
      )}
      <div className="flex shrink-0 items-center gap-2 p-3">
        <DeleteConfirmButton
          help="このクエリを削除"
          onConfirm={() => onAction({ type: "deleteQuery" })}
        />
        <span className="min-w-0 flex-1" />
        <PushButton isDefault onClick={() => onAction({ type: "closeDialog" })}>
          完了
        </PushButton>
      </div>
    </div>
  );
};
