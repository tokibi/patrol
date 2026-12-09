import { describe, expect, it, vi } from "vitest";

import { sampleViewState } from "../../shared/core/test-view-state";
import { renderHtml, textOf } from "../../shared/ui/render-text";
import { Feed } from "./feed";

const noop = vi.fn();
const keep = vi.fn();

const renderFeed = (change: (feed: ReturnType<typeof mainFeed>) => void) => {
  const feed = mainFeed();
  change(feed);
  return renderHtml(
    <Feed
      feed={feed}
      onJumpHandled={noop}
      onJumpToFirstFailure={noop}
      onToggleActivity={noop}
      onToggleChecks={noop}
      onToggleQueryCollapsed={noop}
      width={390}
    />
  );
};

const mainFeed = () => {
  const { screen } = sampleViewState();
  if (screen.type !== "main") {
    throw new Error("sample is the main screen");
  }
  return screen.feed;
};

describe("Feed", () => {
  it("shows the channel name and the count of items in the header", () => {
    const text = textOf(renderFeed(keep));
    expect(text).toContain("要確認");
    expect(text).toContain("3");
  });

  it("lists the pull requests and issues of an expanded query", () => {
    const text = textOf(renderFeed(keep));
    expect(text).toContain("レビュー依頼");
    expect(text).toContain("acme/widgets");
    expect(text).toContain("#412");
    expect(text).toContain("#7");
  });

  it("shows a failing query's error instead of its items", () => {
    expect(textOf(renderFeed(keep))).toContain("検索式を解釈できません");
  });

  it("explains how to add a query when the channel has none", () => {
    const text = textOf(
      renderFeed((feed) => {
        feed.body = { type: "empty", reason: "noQueries" };
      })
    );
    expect(text).toContain("クエリがありません");
  });

  it("explains how to add a channel when there are none", () => {
    const text = textOf(
      renderFeed((feed) => {
        feed.body = { type: "empty", reason: "noChannels" };
      })
    );
    expect(text).toContain("チャンネルがありません");
  });
});
