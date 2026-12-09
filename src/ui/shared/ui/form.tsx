import type { ReactNode } from "react";

import { cx } from "./cx";

/** SwiftUIのgrouped Formの外枠。カードを縦に並べる(寸法は native-form.css) */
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
  /** 脚注。空のときも余白を取る場合は `emptyFooter` */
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
    <div className="form-card rounded-dialog">{children}</div>
    {footer}
  </section>
);

/** カードの見出し。右端にリンクなどを置ける(`children` を右に寄せる) */
export const FormHeader = ({
  title,
  children,
}: {
  title: string;
  children?: ReactNode;
}) => (
  <div className="form-head">
    <span>{title}</span>
    <span className="min-w-0 flex-1" />
    {children}
  </div>
);

/** カードの脚注。10ptで、説明文を置く */
export const FormFooter = ({ children }: { children: ReactNode }) => (
  <div className="form-foot text-caption">{children}</div>
);

interface FormRowProps {
  label?: string;
  /** 内容が上端に揃う行(アイコンのパレット) */
  top?: boolean;
  /** 行の最小の高さ(px)。ポップアップを含む行が、格子の上で38と37に交互になるのを、呼び出し側が決める */
  minHeight?: number;
  /** 親のラベルの下の設定行。字下げして、控えめな色にする */
  indent?: boolean;
  children: ReactNode;
}

/** カードの1行。左にラベル、右にコントロール */
export const FormRow = ({
  label,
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
    {label !== undefined && <span className="form-label">{label}</span>}
    {children}
  </div>
);
