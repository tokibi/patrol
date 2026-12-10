import { SymbolIcon } from "../../shared/ui/symbol-icon";

interface SymbolPaletteProps {
  symbols: string[];
  selected: string;
  onSelect: (symbol: string) => void;
}

/** チャンネルのアイコン選択。全幅8列のグリッドで、選択中はアクセント色の面と枠を付ける */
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
