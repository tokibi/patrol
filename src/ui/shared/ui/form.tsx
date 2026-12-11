import type { ReactNode } from "react";

import { cx } from "./cx";

/** The outer frame of a form. Stacks section cards vertically */
export const FormBody = ({
  className,
  children,
}: {
  className?: string;
  children: ReactNode;
}) => <div className={cx("form-body text-body", className)}>{children}</div>;

interface FormSectionProps {
  /** The heading. If it is only text, make it the content of `FormHeader` */
  header?: ReactNode;
  /** Footnote */
  footer?: ReactNode;
  emptyFooter?: boolean;
  children: ReactNode;
}

/** One card, with its heading and footnote */
export const FormSection = ({
  header,
  footer,
  emptyFooter = false,
  children,
}: FormSectionProps) => (
  <section
    className="form-section"
    data-empty-footer={emptyFooter || undefined}
  >
    {header}
    <div className="form-card rounded-surface">{children}</div>
    {footer}
  </section>
);

/** The card heading. An action can go at the right end */
export const FormHeader = ({
  title,
  children,
}: {
  title: string;
  children?: ReactNode;
}) => (
  <div className="form-head text-meta">
    <span>{title}</span>
    <span className="min-w-0 flex-1" />
    {children}
  </div>
);

/** The card footnote. Holds explanatory text */
export const FormFooter = ({ children }: { children: ReactNode }) => (
  <div className="form-foot text-micro leading-[17px]">{children}</div>
);

interface FormRowProps {
  label?: string;
  /** A short supplement placed directly under the label */
  description?: string;
  /** A row whose content aligns to the top */
  top?: boolean;
  minHeight?: number;
  /** An indented helper row */
  indent?: boolean;
  children: ReactNode;
}

/** One row of a card. The label (and an optional supplement) on the left, the control on the right */
export const FormRow = ({
  label,
  description,
  top,
  minHeight,
  indent,
  children,
}: FormRowProps) => (
  <div
    className="form-row"
    data-indent={indent || undefined}
    data-top={top || undefined}
    style={minHeight === undefined ? undefined : { minHeight }}
  >
    {label !== undefined &&
      (description ? (
        <div className="min-w-0 flex-1">
          <div className="text-body text-ink font-medium">{label}</div>
          <div className="text-micro text-ink-tertiary mt-0.5">
            {description}
          </div>
        </div>
      ) : (
        <span className="form-label text-body text-ink font-medium">
          {label}
        </span>
      ))}
    {children}
  </div>
);
