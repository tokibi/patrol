import type { QueryGroupView } from "../../shared/core";
import { useMessages } from "../../shared/i18n";
import { CountBadge } from "../../shared/ui/count-badge";
import { cx } from "../../shared/ui/cx";
import { IconButton } from "../../shared/ui/icon-button";
import { LinkText } from "../../shared/ui/link-text";
import { SmallButton } from "../../shared/ui/small-button";
import { SymbolIcon } from "../../shared/ui/symbol-icon";
import { IssueRow } from "./issue-row";
import { PullRequestRow } from "./pull-request-row";

interface QueryGroupProps {
  group: QueryGroupView;
  onToggleCollapsed: (queryId: string) => void;
  onToggleChecks: (prId: string) => void;
  onEditQuery: (queryId: string) => void;
}

/** Search query error band (opaque red surface + fix button) */
const QueryErrorStrip = ({
  message,
  onFix,
}: {
  message: string;
  onFix: () => void;
}) => {
  const t = useMessages().feed;
  return (
    <div className="bg-notice-critical border-notice-critical-border flex items-center justify-between gap-2.5 border-b px-3.5 py-1.5 last:border-b-0">
      <div className="flex min-w-0 items-center gap-2">
        <span className="bg-notice-critical-badge text-critical rounded-nested flex size-5 shrink-0 items-center justify-center">
          <SymbolIcon name="exclamationmark.triangle.fill" size={11} />
        </span>
        <div className="text-micro flex min-w-0 items-baseline gap-1.5">
          <span className="text-critical shrink-0 font-semibold">
            {t.searchQueryError}
          </span>
          <span className="text-ink-secondary truncate" title={message}>
            {message}
          </span>
        </div>
      </div>
      <SmallButton onClick={onFix}>{t.fix}</SmallButton>
    </div>
  );
};

/**
 * The query name. Links to the search on GitHub, or is plain text when the query's host was removed.
 * The arrow appears on hover and on keyboard focus. Its space is always there, so the label after the name does not move
 */
const QueryTitle = ({ group }: { group: QueryGroupView }) => {
  const name = (
    <span
      className="text-body text-ink min-w-0 truncate font-semibold"
      data-snap
      title={group.searchQuery}
    >
      {group.name}
    </span>
  );
  if (!group.url) {
    return name;
  }
  return (
    // `relative` puts the link in front of the button that covers the whole band
    <LinkText
      className="group/title relative flex min-w-0 items-center gap-1"
      url={group.url}
    >
      {name}
      <span className="text-ink-tertiary flex shrink-0 opacity-0 transition-opacity duration-150 group-hover/title:opacity-100 group-focus-visible/title:opacity-100">
        <SymbolIcon name="arrow.up.right" size={10} weight="semibold" />
      </span>
    </LinkText>
  );
};

/** The header band at the top of the query card. The title opens the search on GitHub, and the rest of the band folds the card */
const QueryHeader = ({
  group,
  hasDivider,
  onToggleCollapsed,
  onEditQuery,
}: {
  group: QueryGroupView;
  hasDivider: boolean;
  onToggleCollapsed: () => void;
  onEditQuery: () => void;
}) => {
  const messages = useMessages();
  const t = messages.feed;
  return (
    <div
      className={cx(
        "bg-header-band relative flex items-center gap-2 px-3.5 py-1.5",
        hasDivider && "border-separator border-b"
      )}
    >
      <button
        aria-expanded={!group.collapsed}
        aria-label={t.toggleQuery(group.name)}
        className="absolute inset-0"
        onClick={onToggleCollapsed}
        title={group.searchQuery}
        type="button"
      />
      <span className="text-ink-tertiary flex size-4 shrink-0 items-center justify-center">
        <span
          className={cx(
            "transition-transform duration-150",
            !group.collapsed && "rotate-90"
          )}
        >
          <SymbolIcon name="chevron.right" size={10} weight="semibold" />
        </span>
      </span>
      <QueryTitle group={group} />
      {group.hostLabel && (
        <span className="bg-chip text-ink-tertiary text-micro rounded-nested shrink-0 px-1.5 py-px font-medium">
          {group.hostLabel}
        </span>
      )}
      {group.error?.type === "host" && (
        <span
          className="text-ink-tertiary text-micro relative inline-flex shrink-0 items-center gap-1"
          title={messages.queryError.host(
            group.error.kind,
            group.error.hostname
          )}
        >
          <SymbolIcon name="wifi.slash" size={11} />
          <span>{t.hostUnreachable}</span>
        </span>
      )}
      <span className="min-w-1 flex-1" />
      {group.collapsed && group.itemCount > 0 && (
        <CountBadge className="shrink-0" count={group.itemCount} />
      )}
      <IconButton
        box={24}
        className="relative"
        onClick={onEditQuery}
        symbol="gearshape"
        symbolSize={12}
        title={t.querySettings}
      />
    </div>
  );
};

/**
 * The query card. Surrounds one query with a rounded border and integrates a header band at the top.
 * - The count appears subtly at the right end only when collapsed, and is omitted when expanded to avoid duplication
 * - A host outage stays in a quiet inline display on the right of the header, and a search query error shows a band with a "修正" button directly under the header
 */
export const QueryGroup = ({
  group,
  onToggleCollapsed,
  onToggleChecks,
  onEditQuery,
}: QueryGroupProps) => {
  const messages = useMessages();
  const t = messages.feed;
  // A host outage is a state the user cannot fix and it lasts, so it is shown only by "接続不可" in the heading.
  // A mistake in the search query and a host that is not in the host list can be fixed, so they stand out with a band
  const queryError = group.error?.type === "host" ? null : group.error;
  const showItems = !group.collapsed && group.items.length > 0;
  const showEmpty =
    !group.collapsed && group.items.length === 0 && !group.error;

  return (
    <div
      className="bg-panel rounded-surface shadow-card overflow-hidden"
      data-jump={`query:${group.id}`}
    >
      <QueryHeader
        group={group}
        hasDivider={Boolean(queryError || showItems || showEmpty)}
        onEditQuery={() => onEditQuery(group.id)}
        onToggleCollapsed={() => onToggleCollapsed(group.id)}
      />
      {queryError && (
        <QueryErrorStrip
          message={
            queryError.type === "search"
              ? queryError.message
              : messages.queryError.hostNotFound
          }
          onFix={() => onEditQuery(group.id)}
        />
      )}
      {showItems && (
        <div className="divide-separator divide-y">
          {group.items.map((item) =>
            item.type === "pullRequest" ? (
              <PullRequestRow
                key={item.id}
                onToggleChecks={onToggleChecks}
                pr={item}
              />
            ) : (
              <IssueRow issue={item} key={item.id} />
            )
          )}
        </div>
      )}
      {showEmpty && (
        <div className="text-body text-ink-tertiary px-3.5 py-3">
          {t.noMatches}
        </div>
      )}
    </div>
  );
};
