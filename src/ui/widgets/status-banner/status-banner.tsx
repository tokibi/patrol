import type { Locale, StatusView } from "../../shared/core";
import { useLocale, useMessages } from "../../shared/i18n";
import type { Messages } from "../../shared/i18n";
import { cx } from "../../shared/ui/cx";
import { shortTime } from "../../shared/ui/format";
import { SmallButton } from "../../shared/ui/small-button";
import { SymbolIcon } from "../../shared/ui/symbol-icon";
import { useCopyFeedback } from "../../shared/ui/use-copy";

interface BannerConfig {
  symbol: string;
  title: string;
  detail: string;
  command?: string;
  actionLabel?: string;
  tone: "critical" | "caution" | "quiet";
}

/** The content of the status banner. Nothing is shown for ok and settingUp */
const bannerFor = (
  status: StatusView,
  t: Messages,
  locale: Locale
): BannerConfig | null => {
  switch (status.kind) {
    case "authError": {
      return {
        symbol: "exclamationmark.triangle.fill",
        title: t.statusBanner.authError.title,
        detail: t.statusBanner.authError.detail,
        command: "gh auth login",
        actionLabel: t.common.retry,
        tone: "critical",
      };
    }
    case "rateLimited": {
      const detail = status.until
        ? t.statusBanner.rateLimited.resumesAt(shortTime(status.until, locale))
        : t.statusBanner.rateLimited.resumesLater;
      return {
        symbol: "clock",
        title: t.statusBanner.rateLimited.title,
        detail,
        tone: "caution",
      };
    }
    case "networkError": {
      return {
        symbol: "wifi.slash",
        title: t.statusBanner.networkError.title,
        detail: t.statusBanner.networkError.detail,
        actionLabel: t.common.retry,
        tone: "quiet",
      };
    }
    case "ok":
    case "settingUp": {
      return null;
    }
    default: {
      return status satisfies never;
    }
  }
};

const TONE_SURFACE = {
  critical: "bg-notice-critical border-notice-critical-border",
  caution: "bg-notice-caution border-notice-caution-border",
  quiet: "bg-notice-quiet border-notice-quiet-border",
} as const;

const TONE_BADGE = {
  critical: "bg-notice-critical-badge text-critical",
  caution: "bg-notice-caution-badge text-caution",
  quiet: "bg-notice-quiet-badge text-ink-secondary",
} as const;

const TONE_TITLE = {
  critical: "text-critical",
  caution: "text-caution",
  quiet: "text-ink",
} as const;

interface StatusBannerProps {
  status: StatusView;
  onRefresh?: () => void;
}

/**
 * The app-wide status banner. Shown at the very top, outside the right channel frame, as an independent slim bar.
 * It uses an opaque surface color so the gray background does not show through and turn muddy, and when authentication expires it adds a copyable command and a retry button
 */
export const StatusBanner = ({ status, onRefresh }: StatusBannerProps) => {
  const { copied, copy } = useCopyFeedback();
  const t = useMessages();
  const locale = useLocale();

  const banner = bannerFor(status, t, locale);
  if (!banner) {
    return null;
  }

  const copyCommand = () => {
    if (banner.command) {
      copy(banner.command);
    }
  };

  return (
    <output
      className={cx(
        "rounded-surface flex min-h-10 shrink-0 items-center justify-between gap-3 border px-3 py-1.5",
        TONE_SURFACE[banner.tone]
      )}
    >
      <div className="flex min-w-0 items-center gap-2">
        <span
          className={cx(
            "rounded-control flex size-[22px] shrink-0 items-center justify-center",
            TONE_BADGE[banner.tone]
          )}
        >
          <SymbolIcon name={banner.symbol} size={12} />
        </span>
        <div className="text-meta flex min-w-0 flex-wrap items-baseline gap-x-1.5">
          <span className={cx("font-semibold", TONE_TITLE[banner.tone])}>
            {banner.title}
          </span>
          <span className="text-ink-secondary truncate">{banner.detail}</span>
        </div>
      </div>
      <div className="flex shrink-0 items-center gap-1.5">
        {banner.command && (
          <SmallButton
            onClick={copyCommand}
            title={t.statusBanner.copyCommand}
            variant="content"
          >
            <span className="text-micro font-mono">
              <span className="text-ink-tertiary">$ </span>
              {banner.command}
            </span>
            <span
              className={cx(
                "flex items-center",
                copied ? "text-positive" : "text-ink-tertiary"
              )}
            >
              <SymbolIcon
                name={copied ? "checkmark" : "doc.on.doc"}
                size={10}
              />
            </span>
          </SmallButton>
        )}
        {banner.actionLabel && onRefresh && (
          <SmallButton onClick={onRefresh}>{banner.actionLabel}</SmallButton>
        )}
      </div>
    </output>
  );
};
