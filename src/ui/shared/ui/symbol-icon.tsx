const WEIGHTS = [
  "ultralight",
  "thin",
  "light",
  "regular",
  "medium",
  "semibold",
  "bold",
  "heavy",
  "black",
] as const;

type SymbolWeight = (typeof WEIGHTS)[number];

/**
 * SFシンボルの画像のURL。Tauriのシェルがカスタムスキーム `patrol-symbol` で、システムのシンボルをPNGにして返す
 * (画像はライセンス上アプリに同梱しない)。macOSのWebViewの形式で、Windowsでは `http://patrol-symbol.localhost/` になる。
 * `size` はフォントサイズ(pt)、`scale` は画素密度
 */
export const symbolUrl = (
  name: string,
  {
    size = 13,
    weight = "regular",
    scale = 2,
  }: { size?: number; weight?: SymbolWeight; scale?: number } = {}
) =>
  `patrol-symbol://localhost/${name}?size=${size}&weight=${weight}&scale=${scale}`;

interface SymbolIconProps {
  name: string;
  /** フォントサイズ(pt)。アイコンの大きさもこの値(px) */
  size?: number;
  weight?: SymbolWeight;
}

/** SFシンボル。画像のアルファを `mask-image` にして `currentColor` で染めるため、文字と同じ色になる */
export const SymbolIcon = ({
  name,
  size = 13,
  weight = "regular",
}: SymbolIconProps) => (
  <span
    aria-hidden="true"
    className="inline-block shrink-0 bg-current align-middle"
    style={{
      width: size,
      height: size,
      maskImage: `url(${symbolUrl(name, { size, weight })})`,
      maskPosition: "center",
      maskRepeat: "no-repeat",
      maskSize: "contain",
    }}
  />
);
