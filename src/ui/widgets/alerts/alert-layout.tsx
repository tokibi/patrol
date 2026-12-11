import type { ReactNode } from "react";

interface AlertLayoutProps {
  title: string;
  message: string;
  /** Buttons. Lined up from the right, with the default button first */
  children: ReactNode;
}

/** The content of a confirmation and a notice (`NSAlert` in the Swift version). Heading, description, buttons, in that order */
export const AlertLayout = ({ title, message, children }: AlertLayoutProps) => (
  <div className="flex flex-col gap-2 p-5">
    <div className="text-body text-ink font-semibold">{title}</div>
    <div className="text-meta text-ink-secondary break-words whitespace-pre-line">
      {message}
    </div>
    <div className="flex justify-end gap-2 pt-3">{children}</div>
  </div>
);
