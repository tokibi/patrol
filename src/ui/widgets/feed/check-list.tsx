import type { CheckState, ChecksView } from "../../shared/core";
import type { CheckRowView } from "../../shared/core/generated/CheckRowView";
import { useMessages } from "../../shared/i18n";
import { cx } from "../../shared/ui/cx";
import { openInBrowser } from "../../shared/ui/link-text";
import { MiddleTruncated } from "../../shared/ui/middle-truncated";
import { SymbolIcon } from "../../shared/ui/symbol-icon";
import { CHECK_STATE } from "./check-state";

/** The "open" hint at the end of a row. Visible only on row hover */
const OpenMark = () => (
  <span className="text-ink-tertiary flex opacity-0 transition-opacity duration-150 group-hover/check:opacity-100">
    <SymbolIcon name="arrow.up.right" size={10} weight="semibold" />
  </span>
);

const rowClass =
  "group/check rounded-nested flex items-center gap-2 px-2 py-[4px] transition-colors duration-150";

/** A check row. A 6.5px status dot, a job name truncated in the middle, a state label at the right end, and an arrow on hover */
const CheckRow = ({
  check,
  state,
}: {
  check: CheckRowView;
  state: CheckState;
}) => {
  const t = useMessages().feed;
  const style = CHECK_STATE[state];
  const content = (
    <>
      <span
        className={cx(
          "size-[6.5px] shrink-0 rounded-full",
          style.dot,
          style.pulse && "pulse-soft"
        )}
      />
      <MiddleTruncated
        className={cx(
          "text-meta min-w-0 flex-1",
          state === "failure" ? "text-ink font-medium" : "text-ink-secondary"
        )}
        text={check.name}
      />
      <span className={cx("text-micro shrink-0 whitespace-nowrap", style.text)}>
        {t.checkStates[state]}
      </span>
      {check.url && <OpenMark />}
    </>
  );
  const { url } = check;
  if (!url) {
    return <div className={rowClass}>{content}</div>;
  }
  return (
    <a
      className={cx(rowClass, "hover:bg-hover")}
      href={url}
      onClick={(event) => openInBrowser(event, url)}
      title={t.openJobResult}
    >
      {content}
    </a>
  );
};

/**
 * The check list. It expands directly under the PR row as a full-width light band (bg-tint),
 * and quietly lines up each job along the vertical guide rail on the left
 */
export const CheckList = ({
  checks,
}: {
  checks: Extract<ChecksView, { type: "expanded" }>;
}) => {
  const t = useMessages().feed;
  return (
    <div className="bg-tint border-separator border-t py-2 pr-3.5 pl-[42px]">
      <div className="border-border flex flex-col gap-0.5 border-l pl-2.5">
        {checks.groups.flatMap((group, groupIndex) =>
          group.checks.map((check, index) => (
            <CheckRow
              check={check}
              key={`${group.state}:${groupIndex}:${check.name}:${index}`}
              state={group.state}
            />
          ))
        )}
        {checks.more && (
          <a
            className={cx(rowClass, "hover:bg-hover text-ink-tertiary")}
            href={checks.more.url}
            onClick={(event) => {
              if (checks.more) {
                openInBrowser(event, checks.more.url);
              }
            }}
          >
            <span className="size-[6.5px] shrink-0" />
            <span className="text-micro flex-1">
              {t.moreChecks(Number(checks.more.count))}
            </span>
            <OpenMark />
          </a>
        )}
      </div>
    </div>
  );
};
