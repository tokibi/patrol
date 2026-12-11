import { useState } from "react";

import type { ReviewersView } from "../../shared/core";
import type { ReviewerView } from "../../shared/core/generated/ReviewerView";
import { useMessages } from "../../shared/i18n";
import { cx } from "../../shared/ui/cx";

/** The ring that shows the review result. Approved is green, changes requested is orange, comment is gray. None while requested */
const RING: Record<ReviewerView["state"], string> = {
  requested: "border-transparent",
  approved: "border-positive",
  changesRequested: "border-caution",
  commented: "border-muted",
};

const Avatar = ({ reviewer }: { reviewer: ReviewerView }) => {
  // If the image cannot be loaded, the gray circle stays
  const [failed, setFailed] = useState(false);
  const t = useMessages().feed;
  return (
    <span
      className={cx(
        "bg-separator relative size-[18px] shrink-0 rounded-full not-first:-ml-1",
        reviewer.state === "requested" && "opacity-45"
      )}
      title={t.reviewerTitle(reviewer.login, t.reviewerStates[reviewer.state])}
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
      {/* The overlap outline. A ring in the panel background color separates the avatars in front and behind */}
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
 * The reviewer stack. Overlaps 18px avatars in a row and abbreviates extra ones as +N.
 * Keeps the height to 19px so that the title row's spacing does not grow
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
