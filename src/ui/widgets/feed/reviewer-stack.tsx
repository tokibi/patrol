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
        "bg-separator relative size-[18px] shrink-0 rounded-full not-first:-ml-1",
        reviewer.state === "requested" && "opacity-45"
      )}
      title={`${reviewer.login}(${STATE_LABEL[reviewer.state]})`}
    >
      {reviewer.avatarUrl && !failed && (
        <img
          alt=""
          className="absolute inset-0 block size-[18px] rounded-full object-cover"
          draggable={false}
          onError={() => setFailed(true)}
          referrerPolicy="no-referrer"
          src={reviewer.avatarUrl}
        />
      )}
      {/* 重なりの縁取り。パネル背景色の輪で手前と奥のアバターを分ける */}
      <span className="border-panel pointer-events-none absolute -inset-[1.5px] rounded-full border-[2.5px]" />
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
 * レビュワースタック。18pxのアバターを重ねて並べ、多い場合は +N で省略する。
 * タイトル行の余白を広げないよう高さを19pxに収める
 */
export const ReviewerStack = ({ reviewers }: { reviewers: ReviewersView }) => (
  <span className="flex h-[19px] shrink-0 items-center">
    {reviewers.visible.map((reviewer) => (
      <Avatar key={reviewer.login} reviewer={reviewer} />
    ))}
    {reviewers.overflow > 0 && (
      <span
        className="text-micro text-ink-tertiary pl-1.5 font-medium tabular-nums"
        data-snap
      >
        +{reviewers.overflow}
      </span>
    )}
  </span>
);
