import { describe, expect, it, vi } from "vitest";

import { renderHtml, textOf } from "../../shared/ui/render-text";
import { ChannelHeader } from "./channel-header";

const noop = vi.fn();
const SCOPE = {
  type: "channel",
  channel: { id: "c1", name: "要確認", symbol: "tray.full" },
} as const;

describe("ChannelHeader", () => {
  it("shows the channel name without item or query counts", () => {
    const text = textOf(
      renderHtml(
        <ChannelHeader
          activityOpen
          scope={SCOPE}
          onEditChannel={noop}
          onToggleActivity={noop}
          unreadCount={3}
        />
      )
    );
    expect(text).toContain("要確認");
    expect(text).toContain("アクティビティ");
    expect(text).not.toContain("3");
  });

  it("shows unread badge on the activity toggle only when activity is hidden", () => {
    const html = renderHtml(
      <ChannelHeader
        activityOpen={false}
        scope={SCOPE}
        onEditChannel={noop}
        onToggleActivity={noop}
        unreadCount={4}
      />
    );
    expect(html).toContain('aria-label="アクティビティを表示"');
    expect(textOf(html)).toContain("4");
  });

  it("counts several displayed channels, without channel settings", () => {
    const html = renderHtml(
      <ChannelHeader
        activityOpen
        onEditChannel={noop}
        onToggleActivity={noop}
        scope={{ type: "channels", count: 2 }}
        unreadCount={0}
      />
    );
    expect(textOf(html)).toContain("2チャンネルを表示中");
    expect(html).not.toContain("チャンネル設定");
  });
});
