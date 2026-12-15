import { cx } from "./cx";
import logoUrl from "./logo-mark.png";

interface LogoMarkProps {
  className?: string;
}

/**
 * The app's logo, 21 × 16 px. It uses the image's alpha as `mask-image` and colors it with `currentColor`, so it has the same color as the text.
 * The image is 4x the size, so it stays sharp on a Retina display
 */
export const LogoMark = ({ className }: LogoMarkProps) => (
  <span
    aria-hidden="true"
    className={cx("inline-block h-4 w-[21px] shrink-0 bg-current", className)}
    style={{
      maskImage: `url(${logoUrl})`,
      maskPosition: "center",
      maskRepeat: "no-repeat",
      maskSize: "100% 100%",
    }}
  />
);
