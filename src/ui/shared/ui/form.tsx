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

interface FormLabelProps {
  label: string;
  description: string;
  singleLine?: boolean;
}

export const FormLabel = ({
  label,
  description,
  singleLine,
}: FormLabelProps) => (
  <div className="min-w-0 flex-1">
    <div className="text-body text-ink font-medium">{label}</div>
    <div
      className={cx(
        "text-micro text-ink-tertiary mt-0.5",
        singleLine && "truncate"
      )}
      title={singleLine ? description : undefined}
    >
      {description}
    </div>
  </div>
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
  /** Stacks the content under the label, at the full width of the row */
  stack?: boolean;
  children: ReactNode;
}

/** One row of a card. The label (and an optional supplement) on the left and the control on the right, or stacked with `stack` */
export const FormRow = ({
  label,
  description,
  top,
  minHeight,
  indent,
  stack,
  children,
}: FormRowProps) => (
  <div
    className="form-row"
    data-indent={indent || undefined}
    data-stack={stack || undefined}
    data-top={top || undefined}
    style={minHeight === undefined ? undefined : { minHeight }}
  >
    {label !== undefined &&
      (description ? (
        <FormLabel description={description} label={label} />
      ) : (
        <span className="form-label text-body text-ink font-medium">
          {label}
        </span>
      ))}
    {children}
  </div>
);
