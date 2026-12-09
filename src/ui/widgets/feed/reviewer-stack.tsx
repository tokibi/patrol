import { useState } from "react";

import type { ReviewersView } from "../../shared/core";
import type { ReviewerView } from "../../shared/core/generated/ReviewerView";
import { cx } from "../../shared/ui/cx";

const STATE_LABEL: Record<ReviewerView["state"], string> = {
  requested: "レビュー待ち",
  approved: "承認済み",
  changesRequested: "要修正",
  commented: "コメント済み",
};

/** レビュー結果を示すリング。承認は緑、要修正は橙、コメントは灰。依頼中はなし */
const RING: Record<ReviewerView["state"], string> = {
  requested: "border-transparent",
  approved: "border-positive",
  changesRequested: "border-caution",
  commented: "border-muted",
};

const Avatar = ({ reviewer }: { reviewer: ReviewerView }) => {
  // 画像を読めなかったら、灰色の円のまま残す
  const [failed, setFailed] = useState(false);
  return (
    <span
      className={cx(
        "bg-separator relative size-5 shrink-0 rounded-full not-first:-ml-[5px]",
        reviewer.state === "requested" && "opacity-40"
      )}
      title={`${reviewer.login}(${STATE_LABEL[reviewer.state]})`}
    >
      {reviewer.avatarUrl && !failed && (
        <img
          alt=""
          className="absolute inset-0 block size-5 rounded-full"
          draggable={false}
          onError={() => setFailed(true)}
          referrerPolicy="no-referrer"
          src={reviewer.avatarUrl}
        />
      )}
      {/* 重なりの縁取り。パネルの背景色の輪で、手前のアバターと奥のアバターを分ける */}
      <span className="border-panel pointer-events-none absolute -inset-[1.5px] rounded-full border-[3px]" />
      {/* 行ホバー中は背景がホバーの面で塗られるため、縁取りにも同じ色を重ねて合成色を合わせる */}
      <span className="group-hover/row:border-hover pointer-events-none absolute -inset-[1.5px] rounded-full border-[3px] border-transparent" />
      <span
        className={cx(
          "pointer-events-none absolute -inset-[0.75px] rounded-full border-[1.5px]",
          RING[reviewer.state]
        )}
      />
    </span>
  );
};

/**
 * レビュワースタック。アバターを重ねて並べ、多い場合は +N で省略する。
 * 20pxのアバターがタイトル行の高さを押し広げないよう、レイアウトの高さは18pxに固定し、はみ出しは上下1pxずつ逃がす
 */
export const ReviewerStack = ({ reviewers }: { reviewers: ReviewersView }) => (
  <span className="flex h-[18px] shrink-0 items-center">
    {reviewers.visible.map((reviewer) => (
      <Avatar key={reviewer.login} reviewer={reviewer} />
    ))}
    {reviewers.overflow > 0 && (
      <span
        className="text-meta text-ink-secondary pl-2 font-medium tabular-nums"
        data-snap
      >
        +{reviewers.overflow}
      </span>
    )}
  </span>
);
