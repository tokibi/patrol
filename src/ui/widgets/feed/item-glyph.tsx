import { cx } from "../../shared/ui/cx";
import { SymbolIcon } from "../../shared/ui/symbol-icon";

/** 行頭の記号の列。幅は18pxで、開閉のシェブロンとクエリ見出しのシェブロンの中心が縦に揃う */
export const ItemGlyph = ({
  tone,
  children,
}: {
  tone: string;
  children: React.ReactNode;
}) => (
  <span
    className={cx(
      "flex w-[18px] shrink-0 items-start justify-center pt-px",
      tone
    )}
  >
    {children}
  </span>
);

/** 行頭の記号。全シンボル一律14pt */
export const RowSymbol = ({ name }: { name: string }) => (
  <SymbolIcon name={name} size={14} />
);
