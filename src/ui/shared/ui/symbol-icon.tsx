import { cx } from "./cx";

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
 * SFシンボルを返す場所。Tauriのシェルがカスタムスキーム `patrol-symbol` で、システムのシンボルをPNGにして返す
 * (画像はライセンス上アプリに同梱しない)。macOSのWebViewの形式で、Windowsでは `http://patrol-symbol.localhost/` になる。
 * e2eとStorybookでは、シェルがないため、Viteの開発サーバーがキャッシュから返す(e2e/symbols.ts)
 */
const SYMBOL_BASE =
  import.meta.env.MODE === "e2e" || import.meta.env.STORYBOOK === "true"
    ? "/__symbols/"
    : "patrol-symbol://localhost/";

/** 画素密度。PNGの大きさをこの値で割ると、CSSピクセルの大きさになる */
const SCALE = 2;

/**
 * SFシンボルの画像のURL。`size` はフォントサイズ(pt)、`scale` は画素密度
 */
export const symbolUrl = (
  name: string,
  {
    size = 13,
    weight = "regular",
    scale = SCALE,
  }: { size?: number; weight?: SymbolWeight; scale?: number } = {}
) => `${SYMBOL_BASE}${name}?size=${size}&weight=${weight}&scale=${scale}`;

interface SymbolIconProps {
  name: string;
  /** フォントサイズ(pt) */
  size?: number;
  weight?: SymbolWeight;
  className?: string;
}

/**
 * SFシンボル。画像のアルファを `mask-image` にして `currentColor` で染めるため、文字と同じ色になる。
 * 大きさは、SwiftUIの `Image(systemName:)` と同じシンボル固有の枠で、PNGの画素数から決まる(正方形ではない)。
 * その枠を要素に与えるため、見えない `img` を中に置いている(`srcset` の 2x で、画素数の半分のCSSピクセルになる)
 */
export const SymbolIcon = ({
  name,
  size = 13,
  weight = "regular",
  className,
}: SymbolIconProps) => {
  const url = symbolUrl(name, { size, weight });
  return (
    <span
      aria-hidden="true"
      className={cx(
        // マスクが重なり順の新しい層を作るため、行全体を覆うボタンの手前に出る。クリックはボタンへ通す
        "pointer-events-none inline-block shrink-0 bg-current",
        className
      )}
      style={{
        maskImage: `url(${url})`,
        maskPosition: "center",
        maskRepeat: "no-repeat",
        maskSize: "100% 100%",
      }}
    >
      <img
        alt=""
        className="invisible block"
        draggable={false}
        srcSet={`${url} ${SCALE}x`}
      />
    </span>
  );
};
