import { useLayoutEffect, useRef } from "react";

import { cx } from "./cx";
import { openInBrowser } from "./link-text";
import { observeResize } from "./resize";
import { applyPushOut } from "./typography";

interface TitleLinkProps {
  text: string;
  url: string;
  /** Such as a Draft PR, sinks the title one step */
  dimmed?: boolean;
  className?: string;
}

/**
 * A row title (PR, issue, activity). Shows up to two lines so that the point can still be read when it comes at the end of a Japanese sentence.
 * The wrapping is matched to Core Text so the second line is not just one character (`applyPushOut`).
 * The measuring code writes the string, not React. Redrawing the title would make the DOM disagree, so it has no children
 */
export const TitleLink = ({ text, url, dimmed, className }: TitleLinkProps) => {
  const ref = useRef<HTMLAnchorElement>(null);
  useLayoutEffect(() => {
    const link = ref.current;
    if (!link) {
      return;
    }
    return observeResize(link.parentElement ?? link, () =>
      applyPushOut(link, text)
    );
  }, [text]);

  return (
    <span
      // Only the two-line title gets Core Text's automatic spacing between Japanese and Latin text. A one-line Text does not
      className={cx(
        "text-title relative line-clamp-2 min-w-0 font-medium [text-autospace:normal]",
        dimmed ? "text-ink-secondary" : "text-ink",
        className
      )}
    >
      <a
        aria-label={text}
        className="cursor-pointer hover:underline"
        href={url}
        onClick={(event) => openInBrowser(event, url)}
        ref={ref}
      />
    </span>
  );
};
