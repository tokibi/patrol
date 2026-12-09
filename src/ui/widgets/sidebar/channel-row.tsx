import type { ReactNode } from "react";

import type { ChannelSummary } from "../../shared/core/generated/ChannelSummary";
import { cx } from "../../shared/ui/cx";
import { SymbolIcon } from "../../shared/ui/symbol-icon";

interface ChannelRowProps {
  /** 未所属グループ（削除済みチャンネルを参照するクエリの受け皿）は null。選択・追加・設定はできない */
  channel: ChannelSummary | null;
  selected: boolean;
  collapsed: boolean;
  canAddQuery: boolean;
  onSelect: () => void;
  onToggleCollapse: () => void;
  onAddQuery: () => void;
  onEdit: () => void;
}

/** 行内の小さな操作。行全体を覆う選択のボタンより手前に置く */
const InlineButton = ({
  title,
  onClick,
  className,
  children,
}: {
  title: string;
  onClick: () => void;
  className?: string;
  children: ReactNode;
}) => (
  <button
    aria-label={title}
    className={cx("relative items-center justify-center", className)}
    onClick={onClick}
    title={title}
    type="button"
  >
    {children}
  </button>
);

/** ホバーで右端に出る操作。設定（⚙）、クエリ追加（+）、開閉のシェブロン。折りたたみ中は、シェブロンだけがホバーなしでも薄く残る */
const ChannelActions = ({
  collapsed,
  canEdit,
  canAddQuery,
  onToggleCollapse,
  onAddQuery,
  onEdit,
}: {
  collapsed: boolean;
  canEdit: boolean;
  canAddQuery: boolean;
  onToggleCollapse: () => void;
  onAddQuery: () => void;
  onEdit: () => void;
}) => (
  <>
    {canEdit && (
      <InlineButton
        className="text-ink-secondary hidden group-hover/row:flex"
        onClick={onEdit}
        title="チャンネル設定"
      >
        <SymbolIcon name="gearshape" size={12} />
      </InlineButton>
    )}
    {canEdit && canAddQuery && (
      <InlineButton
        className="text-ink-secondary hidden group-hover/row:flex"
        onClick={onAddQuery}
        title="このチャンネルにクエリを追加"
      >
        <SymbolIcon name="plus" size={12} weight="medium" />
      </InlineButton>
    )}
    {/* 折りたたみ中は、左向きのまま。展開中は、行の内側を向く下向き */}
    <InlineButton
      className={cx(
        "text-ink-tertiary w-3.5 group-hover/row:text-ink-secondary",
        collapsed ? "flex" : "hidden group-hover/row:flex"
      )}
      onClick={onToggleCollapse}
      title={collapsed ? "クエリを表示" : "クエリを隠す"}
    >
      <span className={collapsed ? undefined : "-rotate-90"}>
        <SymbolIcon name="chevron.left" size={10} weight="semibold" />
      </span>
    </InlineButton>
  </>
);

/**
 * チャンネル行。サイドバー最上位の行で、クリックで選択する。選択は背景ではなく、ウェイトと明度で示す
 * （レールの濃さと合わせて「今ここ」を作る）。ホバーで右端に操作が出る。
 * 未所属グループ（channelがnull）は、選択も操作もできない
 */
export const ChannelRow = ({
  channel,
  selected,
  collapsed,
  canAddQuery,
  onSelect,
  onToggleCollapse,
  onAddQuery,
  onEdit,
}: ChannelRowProps) => (
  <div
    className={cx(
      "group/row rounded-row hover:bg-hover relative flex items-center gap-1.5 px-2 py-1.5",
      selected ? "text-ink" : "text-ink-secondary"
    )}
  >
    {/* 行全体を覆う選択のボタン。入れ子のボタンは作れないので、小さな操作はこの手前に重ねる */}
    {channel && (
      <button
        aria-label={`${channel.name}を選択`}
        className="rounded-row absolute inset-0"
        onClick={onSelect}
        type="button"
      />
    )}
    <span className="flex w-3.5 shrink-0 justify-center">
      <SymbolIcon
        name={channel?.symbol ?? "questionmark.circle.dashed"}
        size={12}
      />
    </span>
    <span
      className={cx(
        "text-body whitespace-nowrap",
        selected ? "font-semibold" : "font-medium"
      )}
      data-snap
    >
      {channel?.name ?? "不明なチャンネル"}
    </span>
    <span className="min-w-1 flex-1" />
    <ChannelActions
      canAddQuery={canAddQuery}
      canEdit={channel !== null}
      collapsed={collapsed}
      onAddQuery={onAddQuery}
      onEdit={onEdit}
      onToggleCollapse={onToggleCollapse}
    />
  </div>
);
