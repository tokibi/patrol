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
      onEditChannel={noop}
      onEditQuery={noop}
      onJumpHandled={noop}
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

const renderWithUrl = (url: string | null) =>
  renderFeed((feed) => {
    if (feed.body.type === "groups") {
      for (const group of feed.body.groups) {
        group.url = url;
      }
    }
  });

describe("Feed", () => {
  it("lists the pull requests and issues of an expanded query", () => {
    const text = textOf(renderFeed(keep));
    expect(text).toContain("レビュー依頼");
    expect(text).toContain("acme/widgets");
    expect(text).toContain("#412");
    expect(text).toContain("#7");
  });

  it("shows a failing query's syntax error strip with a fix button", () => {
    const text = textOf(renderFeed(keep));
    expect(text).toContain("検索式エラー");
    expect(text).toContain("検索式を解釈できません");
    expect(text).toContain("修正");
  });

  it("shows a non-default host tag and collapsed item count on query cards", () => {
    const text = textOf(renderFeed(keep));
    expect(text).toContain("ghes.example.test");
    // The count of a collapsed query is a badge with only the number
    expect(text).toContain("ghes.example.test 1");
    expect(text).not.toContain("1件");
  });

  it("links a query's title to its search only when it has a URL", () => {
    const url = "https://github.com/pulls?q=is%3Apr";
    expect(renderWithUrl(url)).toContain(`href="${url}"`);
    expect(renderWithUrl(null)).not.toContain(`href="${url}"`);
    expect(textOf(renderWithUrl(null))).toContain("レビュー依頼");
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

  it("heads each displayed channel with its name, settings and queries", () => {
    const html = renderFeed((feed) => {
      const groups = feed.body.type === "groups" ? feed.body.groups : [];
      feed.body = {
        type: "channels",
        sections: [
          {
            channel: { id: "c1", name: "要確認", symbol: "tray.full" },
            groups,
          },
          {
            channel: { id: "c2", name: "メンテナンス", symbol: "wrench" },
            groups: [],
          },
        ],
      };
    });
    const headings = [...html.matchAll(/<h2[^>]*>(?<name>[^<]*)<\/h2>/gu)].map(
      (match) => match.groups?.name
    );
    expect(headings).toEqual(["要確認", "メンテナンス"]);
    expect(html.match(/aria-label="チャンネル設定"/gu)).toHaveLength(2);
    const text = textOf(html);
    expect(text).toContain("レビュー依頼");
    expect(text.indexOf("クエリがありません")).toBeGreaterThan(
      text.indexOf("メンテナンス")
    );
  });
});
