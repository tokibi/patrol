import { describe, expect, it, vi } from "vitest";

import type { ActivityView } from "../../shared/core";
import { sampleViewState } from "../../shared/core/test-view-state";
import { renderHtml, textOf } from "../../shared/ui/render-text";
import { Activity } from "./activity";

const noop = vi.fn();

const sampleActivity = (): ActivityView => {
  const { screen } = sampleViewState();
  if (screen.type !== "main" || !screen.activity) {
    throw new Error("sample shows the activity pane");
  }
  return screen.activity;
};

const renderActivity = (activity: ActivityView) =>
  renderHtml(
    <Activity
      activity={activity}
      onArchive={noop}
      onSetTab={noop}
      onToggleActivity={noop}
      width={390}
    />
  );

describe("Activity", () => {
  it("shows both tabs with their counts", () => {
    const text = textOf(renderActivity(sampleActivity()));
    expect(text).toContain("未読");
    expect(text).toContain("2");
    expect(text).toContain("アーカイブ");
    expect(text).toContain("5");
  });

  it("lists the entries under their day heading, with the repository and number", () => {
    const text = textOf(renderActivity(sampleActivity()));
    expect(text).toContain("今日");
    expect(text).toContain("acme/widgets");
    expect(text).toContain("#412");
  });

  it("shows only the first line of a comment's excerpt", () => {
    const text = textOf(renderActivity(sampleActivity()));
    expect(text).toContain("再現しました");
    expect(text).not.toContain("手順は以下です");
  });

  it("offers archiving only when the core allows it", () => {
    const activity = sampleActivity();
    expect(renderActivity(activity)).toContain("group-hover/col:opacity-100");
    activity.canArchive = false;
    expect(renderActivity(activity)).not.toContain(
      "group-hover/col:opacity-100"
    );
  });

  it("says so when there is nothing to show", () => {
    const activity = sampleActivity();
    activity.groups = [];
    expect(textOf(renderActivity(activity))).toContain("なし");
  });
});
