import type { ReactNode } from "react";

interface AlertLayoutProps {
  title: string;
  message: string;
  /** ボタン。右から、既定のボタンを先頭にして並べる */
  children: ReactNode;
}

/** 確認と通知の中身(Swift版では `NSAlert`)。見出し、説明、ボタンの順 */
export const AlertLayout = ({ title, message, children }: AlertLayoutProps) => (
  <div className="flex flex-col gap-2 p-5">
    <div className="text-body text-ink font-semibold">{title}</div>
    <div className="text-meta text-ink-secondary break-words whitespace-pre-line">
      {message}
    </div>
    <div className="flex justify-end gap-2 pt-3">{children}</div>
  </div>
);
