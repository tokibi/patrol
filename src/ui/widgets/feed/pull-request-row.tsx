import type {
  CiGlyph,
  PullRequestRow as PullRequestRowView,
} from "../../shared/core";
import { cx } from "../../shared/ui/cx";
import { relativeTime } from "../../shared/ui/format";
import { LinkText } from "../../shared/ui/link-text";
import { TitleLink } from "../../shared/ui/title-link";
import { useNow } from "../../shared/ui/use-now";
import { CheckList } from "./check-list";
import { CheckSummary } from "./check-summary";
import { ItemGlyph, RowSymbol } from "./item-glyph";
import { LabelChips } from "./label-chips";
import { ReviewerStack } from "./reviewer-stack";

/** 行頭のCI状態。失敗は線画の赤い×丸、成功と保留は控えめなグレーで統一する */
const CI_GLYPH: Record<
  CiGlyph,
  { symbol: string; tone: string; pulse?: boolean }
> = {
  failure: { symbol: "xmark.circle", tone: "text-critical" },
  success: { symbol: "checkmark.circle", tone: "text-ink-tertiary" },
  pending: { symbol: "circle.dotted", tone: "text-caution", pulse: true },
  notRun: { symbol: "circle", tone: "text-ink-faint" },
};

interface PullRequestRowProps {
  pr: PullRequestRowView;
  onToggleChecks: (prId: string) => void;
}

/**
 * PR行。3行構成で各要素の視線位置を固定する:
 * - 1行目: CIアイコン + タイトル + 18pxレビュワーアバター
 * - 2行目: repo#番号 ←→ 右端固定の更新時刻 + マイクロCIセグメントバー
 * - 3行目(該当時のみ): 破線Draftバッジ + 透明枠線ラベルチップ
 */
export const PullRequestRow = ({ pr, onToggleChecks }: PullRequestRowProps) => {
  const now = useNow();
  const hasChecks = pr.checks.type !== "none";
  const isExpanded = pr.checks.type === "expanded";
  const glyph = CI_GLYPH[pr.ciGlyph];
  const hasBadges = pr.isDraft || pr.labels.visible.length > 0;

  return (
    <div data-jump={`item:${pr.id}`}>
      <div className="group/row hover:bg-hover relative flex items-start gap-2.5 px-3.5 py-2.5 transition-colors duration-150">
        {/* 行見出し全体を覆うcheck展開ボタン。リンクはこの手前に重ねる */}
        {hasChecks && (
          <button
            aria-expanded={isExpanded}
            aria-label="checkの一覧を開閉"
            className="absolute inset-0"
            onClick={() => onToggleChecks(pr.id)}
            type="button"
          />
        )}
        <ItemGlyph tone={cx(glyph.tone, glyph.pulse && "pulse-soft")}>
          <RowSymbol name={glyph.symbol} />
        </ItemGlyph>
        <div className="flex min-w-0 flex-1 flex-col">
          {/* 1行目: タイトルと18pxレビュワー */}
          <div className="flex items-start gap-2.5">
            <TitleLink dimmed={pr.isDraft} text={pr.title} url={pr.url} />
            <span className="min-w-0 flex-1" />
            {pr.reviewers.visible.length > 0 && (
              <ReviewerStack reviewers={pr.reviewers} />
            )}
          </div>
          {/* 2行目: repo#番号 ←→ 更新時刻とCIバー（ラベル数で位置がずれない） */}
          <div className="mt-1 flex min-w-0 items-center justify-between gap-3">
            <LinkText
              className="text-meta text-ink-tertiary hover:text-ink relative min-w-0 truncate"
              url={pr.url}
            >
              <span data-snap>{`${pr.repository}#${pr.number}`}</span>
            </LinkText>
            <div className="flex shrink-0 items-center gap-2.5">
              <span
                className="text-micro text-ink-tertiary whitespace-nowrap tabular-nums"
                data-snap
              >
                {relativeTime(Date.parse(pr.updatedAt), now)}
              </span>
              {pr.checkSummary.length > 0 && (
                <CheckSummary
                  expanded={isExpanded}
                  hasChecks={hasChecks}
                  segments={pr.checkSummary}
                />
              )}
            </div>
          </div>
          {/* 3行目: Draftバッジ（破線）＋ラベル（透明枠線） */}
          {hasBadges && (
            <div className="mt-1.5 flex flex-wrap items-center gap-1.5">
              {pr.isDraft && (
                <span className="border-draft-border text-ink-tertiary text-caption rounded-nested border border-dashed px-1.5 py-px font-medium">
                  Draft
                </span>
              )}
              <LabelChips labels={pr.labels} />
            </div>
          )}
        </div>
      </div>
      {pr.checks.type === "expanded" && <CheckList checks={pr.checks} />}
    </div>
  );
};
