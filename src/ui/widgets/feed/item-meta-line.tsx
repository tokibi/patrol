import type { ReactNode } from "react";

import { useLocale } from "../../shared/i18n";
import { relativeTime } from "../../shared/ui/format";
import { LinkText } from "../../shared/ui/link-text";
import { useNow } from "../../shared/ui/use-now";

interface ItemMetaLineProps {
  url: string;
  repository: string;
  number: bigint;
  /** ISO 8601 */
  updatedAt: string;
  /** What goes to the right of the update time (the CI bar of a PR) */
  children?: ReactNode;
}

/** The second line of a PR row and an issue row. Pins the `repo#番号` link to the left and the update time (and what follows it, if any) to the right end */
export const ItemMetaLine = ({
  url,
  repository,
  number,
  updatedAt,
  children,
}: ItemMetaLineProps) => {
  const now = useNow();
  const locale = useLocale();
  return (
    <div className="mt-0.5 flex min-w-0 items-center justify-between gap-3">
      <LinkText
        className="text-meta text-ink-secondary hover:text-ink relative min-w-0 truncate"
        url={url}
      >
        <span data-snap>{`${repository}#${number}`}</span>
      </LinkText>
      <div className="flex shrink-0 items-center gap-2.5">
        <span
          className="text-meta text-ink-tertiary whitespace-nowrap tabular-nums"
          data-snap
        >
          {relativeTime(Date.parse(updatedAt), now, locale)}
        </span>
        {children}
      </div>
    </div>
  );
};
