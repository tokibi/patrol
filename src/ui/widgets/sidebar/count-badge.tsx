interface CountBadgeProps {
  count: number;
  hasFailure: boolean;
}

/**
 * 行の右端に出す、失敗ありの赤丸と控えめな件数。チャンネル行(折り畳み時)とクエリ行で同じ見た目にする。
 * どちらも出すものがなければ何も描かない。行にホバーすると、操作のボタンに替わる
 */
export const CountBadge = ({ count, hasFailure }: CountBadgeProps) => {
  if (count === 0 && !hasFailure) {
    return null;
  }
  return (
    <span className="inline-flex shrink-0 items-center gap-1.5 group-hover/row:hidden">
      {hasFailure && (
        <span
          className="bg-critical size-[5.5px] shrink-0 rounded-full"
          title="チェック失敗あり"
        />
      )}
      {count > 0 && (
        <span className="text-micro text-ink-tertiary tabular-nums" data-snap>
          {count}
        </span>
      )}
    </span>
  );
};
