import { cx } from "../../shared/ui/cx";
import { SymbolIcon } from "../../shared/ui/symbol-icon";

/** The column of symbols at the row start. It is 18px wide, and the centers of the expand/collapse chevron and the query heading chevron line up vertically */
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

/** The symbol at the row start. 14pt for every symbol */
export const RowSymbol = ({ name }: { name: string }) => (
  <SymbolIcon name={name} size={14} />
);
