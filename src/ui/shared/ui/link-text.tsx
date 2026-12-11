import type { MouseEvent, ReactNode } from "react";

import { openUrl } from "../core";
import { cx } from "./cx";

/** Click on the link. It does not navigate; it opens in the browser */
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

/** External link text that shows an underline and a pointer cursor on hover (RepoLink in the Swift version) */
export const LinkText = ({ url, className, children }: LinkTextProps) => (
  <a
    className={cx("cursor-pointer hover:underline", className)}
    href={url}
    onClick={(event) => openInBrowser(event, url)}
  >
    {children}
  </a>
);
