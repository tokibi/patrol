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
 * Where SF symbols come from. The Tauri shell turns the system symbol into a PNG and returns it through the custom scheme `patrol-symbol`
 * (the images are not bundled in the app because of their license). This is the macOS WebView form; on Windows it is `http://patrol-symbol.localhost/`.
 * In e2e and Storybook there is no shell, so the Vite dev server returns it from the cache (e2e/symbols.ts)
 */
const SYMBOL_BASE =
  import.meta.env.MODE === "e2e" || import.meta.env.STORYBOOK === "true"
    ? "/__symbols/"
    : "patrol-symbol://localhost/";

/** Pixel density. Dividing the PNG size by this value gives the size in CSS pixels */
const SCALE = 2;

/**
 * The URL of the SF symbol image. `size` is the font size (pt) and `scale` is the pixel density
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
  /** Font size (pt) */
  size?: number;
  weight?: SymbolWeight;
  className?: string;
}

/**
 * An SF symbol. It uses the image's alpha as `mask-image` and colors it with `currentColor`, so it has the same color as the text.
 * The size is the symbol-specific box that matches SwiftUI's `Image(systemName:)`, decided by the pixel count of the PNG (it is not square).
 * To give that box to the element, an invisible `img` is placed inside (at 2x in `srcset`, it becomes half the pixel count in CSS pixels)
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
        // The mask creates a new layer in the stacking order, so it appears in front of the button that covers the whole row. The click is passed through to the button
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
