import type { MouseEvent, ReactNode } from "react";

import { openUrl } from "../core";
import { cx } from "./cx";

/** リンクのクリック。ページ遷移はさせず、ブラウザで開く */
export const openInBrowser = (event: MouseEvent, url: string) => {
  event.preventDefault();
  event.stopPropagation();
  openUrl(url);
};

interface LinkTextProps {
  url: string;
  className?: string;
  children: ReactNode;
}

/** ホバーで下線とポインタカーソルが出る、外部リンクのテキスト（Swift版の RepoLink） */
export const LinkText = ({ url, className, children }: LinkTextProps) => (
  <a
    className={cx("cursor-pointer hover:underline", className)}
    href={url}
    onClick={(event) => openInBrowser(event, url)}
  >
    {children}
  </a>
);
