import { SymbolIcon } from "../../shared/ui/symbol-icon";

interface SymbolPaletteProps {
  symbols: string[];
  selected: string;
  onSelect: (symbol: string) => void;
}

/** チャンネルのアイコンの選択。8列のグリッドで、選択中は面が付く(Swift版の `SymbolPalettePicker`) */
export const SymbolPalette = ({
  symbols,
  selected,
  onSelect,
}: SymbolPaletteProps) => (
  <div className="palette">
    {symbols.map((symbol) => (
      <button
        aria-pressed={symbol === selected}
        className="palette-cell"
        key={symbol}
        onClick={() => onSelect(symbol)}
        title={symbol}
        type="button"
      >
        <SymbolIcon name={symbol} size={13} />
      </button>
    ))}
  </div>
);
