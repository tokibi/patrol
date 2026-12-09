import type { StatusView } from "../../shared/core";
import { cx } from "../../shared/ui/cx";
import { shortTime } from "../../shared/ui/format";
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

/** 状況バナーの中身。ok と settingUp では何も出さない */
const bannerFor = (status: StatusView): BannerConfig | null => {
  switch (status.kind) {
    case "authError": {
      return {
        symbol: "exclamationmark.triangle.fill",
        title: "GitHub の認証が切れています",
        detail: "ターミナルで再認証してください",
        command: "gh auth login",
        actionLabel: "再試行",
        tone: "critical",
      };
    }
    case "rateLimited": {
      const detail = status.until
        ? `${shortTime(status.until)}に自動で再開します`
        : "しばらく待ってから自動で再開します";
      return {
        symbol: "clock",
        title: "API レート制限中",
        detail,
        tone: "caution",
      };
    }
    case "networkError": {
      return {
        symbol: "wifi.slash",
        title: "オフライン",
        detail: "前回の取得結果を表示しています",
        actionLabel: "再試行",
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
 * アプリ全体のステータスバナー。右側のチャンネル枠の外・最上部に独立したスリムバーとして表示する。
 * グレー背景が透けて濁らないよう不透明な面色を使い、認証切れ時はコピー可能なコマンドと再試行ボタンを添える
 */
export const StatusBanner = ({ status, onRefresh }: StatusBannerProps) => {
  const { copied, copy } = useCopyFeedback();

  const banner = bannerFor(status);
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
          <button
            className="bg-panel text-ink shadow-button rounded-control hover:bg-hover inline-flex h-6 items-center gap-1.5 px-2 transition-colors duration-150"
            onClick={copyCommand}
            title="クリックしてコマンドをコピー"
            type="button"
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
          </button>
        )}
        {banner.actionLabel && onRefresh && (
          <button
            className="bg-panel text-ink shadow-button rounded-control hover:bg-hover text-micro inline-flex h-6 items-center px-2.5 font-medium transition-colors duration-150"
            onClick={onRefresh}
            type="button"
          >
            {banner.actionLabel}
          </button>
        )}
      </div>
    </output>
  );
};
