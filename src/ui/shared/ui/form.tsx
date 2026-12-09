import type { ReactNode } from "react";

import { cx } from "./cx";

/** フォームの外枠。セクションカードを縦に並べる */
export const FormBody = ({
  className,
  children,
}: {
  className?: string;
  children: ReactNode;
}) => <div className={cx("form-body text-body", className)}>{children}</div>;

interface FormSectionProps {
  /** 見出し。文字だけなら `FormHeader` の中身にする */
  header?: ReactNode;
  /** 脚注 */
  footer?: ReactNode;
  emptyFooter?: boolean;
  children: ReactNode;
}

/** カード1枚と、その見出しと脚注 */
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

/** カードの見出し。右端に操作を置ける */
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

/** カードの脚注。説明文を置く */
export const FormFooter = ({ children }: { children: ReactNode }) => (
  <div className="form-foot text-micro leading-[17px]">{children}</div>
);

interface FormRowProps {
  label?: string;
  /** ラベル直下に添える短い補足 */
  description?: string;
  /** 内容が上端に揃う行 */
  top?: boolean;
  minHeight?: number;
  /** 字下げした補助行 */
  indent?: boolean;
  children: ReactNode;
}

/** カードの1行。左にラベル(と任意の補足)、右にコントロール */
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
