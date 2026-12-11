import type {
  CiGlyph,
  PullRequestRow as PullRequestRowView,
} from "../../shared/core";
import { useMessages } from "../../shared/i18n";
import { cx } from "../../shared/ui/cx";
import { TitleLink } from "../../shared/ui/title-link";
import { CheckList } from "./check-list";
import { CheckSummary } from "./check-summary";
import { ItemGlyph, RowSymbol } from "./item-glyph";
import { ItemMetaLine } from "./item-meta-line";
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
 * A pull request row. It has three lines, which fix where the eye lands on each element:
 * - Line 1: CI icon + title + 18px reviewer avatar
 * - Line 2: repo#number ←→ update time pinned to the right edge + micro CI segment bar
 * - Line 3 (only when it applies): dashed Draft badge + label chip with a transparent border
 *
 * The title decides the height of line 1. If an element in the row, such as the avatar, pushes it taller, a row without labels gets a gap between the title and the meta line
 */
export const PullRequestRow = ({ pr, onToggleChecks }: PullRequestRowProps) => {
  const t = useMessages();
  const hasChecks = pr.checks.type !== "none";
  const isExpanded = pr.checks.type === "expanded";
  const glyph = CI_GLYPH[pr.ciGlyph];
  const hasBadges = pr.isDraft || pr.labels.visible.length > 0;

  return (
    <div>
      <div className="group/row hover:bg-hover relative flex items-start gap-2.5 px-3.5 py-2 transition-colors duration-150">
        {/* 行見出し全体を覆うcheck展開ボタン。リンクはこの手前に重ねる */}
        {hasChecks && (
          <button
            aria-expanded={isExpanded}
            aria-label={t.feed.toggleChecks}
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
          <ItemMetaLine
            number={pr.number}
            repository={pr.repository}
            updatedAt={pr.updatedAt}
            url={pr.url}
          >
            {pr.checkSummary.length > 0 && (
              <CheckSummary
                expanded={isExpanded}
                hasChecks={hasChecks}
                segments={pr.checkSummary}
              />
            )}
          </ItemMetaLine>
          {/* 3行目: Draftバッジ（破線）＋ラベル（透明枠線） */}
          {hasBadges && (
            <div className="mt-1 flex flex-wrap items-center gap-1.5">
              {pr.isDraft && (
                <span className="border-draft-border text-ink-tertiary text-micro rounded-nested border border-dashed px-1.5 py-px font-medium">
                  {t.common.draft}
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
