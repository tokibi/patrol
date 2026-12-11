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

/** The CI state at the row start. Failure is a line-drawn red x in a circle; success and pending are unified in a muted gray */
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
        {/* The check expand button that covers the whole row heading. Links are layered in front of it */}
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
          {/* Row 1: the title and the 18px reviewers */}
          <div className="flex items-start gap-2.5">
            <TitleLink dimmed={pr.isDraft} text={pr.title} url={pr.url} />
            <span className="min-w-0 flex-1" />
            {pr.reviewers.visible.length > 0 && (
              <ReviewerStack reviewers={pr.reviewers} />
            )}
          </div>
          {/* Row 2: repo#number ←→ update time and CI bar (the position does not shift with the number of labels) */}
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
          {/* Row 3: Draft badge (dashed) + labels (transparent border) */}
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
