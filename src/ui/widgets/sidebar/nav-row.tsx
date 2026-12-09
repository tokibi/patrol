import { cx } from "../../shared/ui/cx";
import { SymbolIcon } from "../../shared/ui/symbol-icon";

interface NavRowProps {
  title: string;
  symbol: string;
  selected: boolean;
  onClick: () => void;
}

/** ナビ行。サイドバー下部の設定への入口。選択中は面が付く */
export const NavRow = ({ title, symbol, selected, onClick }: NavRowProps) => (
  <button
    className={cx(
      "rounded-row m-1.5 flex items-center gap-1.5 px-2 py-1.5 text-left",
      selected ? "bg-selected" : "hover:bg-hover"
    )}
    onClick={onClick}
    type="button"
  >
    <span className="text-ink-secondary flex w-[18px] shrink-0 justify-center">
      <SymbolIcon name={symbol} size={12} />
    </span>
    <span className="text-title text-ink whitespace-nowrap" data-snap>
      {title}
    </span>
  </button>
);
