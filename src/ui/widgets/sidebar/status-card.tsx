import type { StatusView } from "../../shared/core";
import { shortTime } from "../../shared/ui/format";
import { SymbolIcon } from "../../shared/ui/symbol-icon";

/** 認証エラーの文言。コアは種類だけを渡し、文言はUIが決める（Swift版の `reloginMessage`） */
const RELOGIN_MESSAGE =
  "GitHubの認証が切れているため、ターミナルで gh auth login を実行してください。";

interface Card {
  symbol: string;
  message: string;
  /** 面の薄い塗りと、アイコンの色 */
  tone: "critical" | "caution" | "quiet";
}

/** 状況カードの中身。ok と settingUp では何も出さない（Patrolは、一部のホストだけ失敗している間もokのまま） */
const cardFor = (status: StatusView): Card | null => {
  switch (status.kind) {
    case "authError": {
      return {
        symbol: "exclamationmark.triangle.fill",
        message: RELOGIN_MESSAGE,
        tone: "critical",
      };
    }
    case "rateLimited": {
      const suffix = status.until ? `(${shortTime(status.until)}に再開)` : "";
      return {
        symbol: "clock",
        message: `レート制限中${suffix}`,
        tone: "caution",
      };
    }
    case "networkError": {
      return {
        symbol: "wifi.slash",
        message: "オフラインのため、前回の取得結果を表示しています",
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

const TONE_FILL = {
  critical: "bg-critical/10",
  caution: "bg-caution/10",
  quiet: "bg-ink-secondary/10",
} as const;

const TONE_ICON = {
  critical: "text-critical",
  caution: "text-caution",
  quiet: "text-ink-secondary",
} as const;

/**
 * 状況カード（ステータスバナー）。サイドバー下部の「設定」の真上に固定し、クエリ一覧が長くても隠れないようにする。
 * 認証は赤（要行動）、レート制限は橙（待機）、ネットワーク断はグレー（自動復帰）。通知に徹するので、操作は持たない
 */
export const StatusCard = ({ status }: { status: StatusView }) => {
  const card = cardFor(status);
  if (!card) {
    return null;
  }
  return (
    <output
      className={`rounded-surface mx-1.5 mt-1.5 flex items-start gap-2 p-2.5 ${TONE_FILL[card.tone]}`}
    >
      {/* 円のグリフは、上端揃えのままだと文字より半歩下がって見えるため、1px下げる */}
      <span className={`mt-px ${TONE_ICON[card.tone]}`}>
        <SymbolIcon name={card.symbol} size={12} />
      </span>
      <span className="text-meta text-ink min-w-0 flex-1">{card.message}</span>
    </output>
  );
};
