import { SymbolIcon } from "../../shared/ui/symbol-icon";

interface SymbolPaletteProps {
  symbols: string[];
  selected: string;
  onSelect: (symbol: string) => void;
}

/** Channel icon picker. A full-width eight-column grid; the selected one gets an accent-colored surface and border */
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
        <SymbolIcon name={symbol} size={14} />
      </button>
    ))}
  </div>
);
