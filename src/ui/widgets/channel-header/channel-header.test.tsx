import { describe, expect, it, vi } from "vitest";

import { renderHtml, textOf } from "../../shared/ui/render-text";
import { ChannelHeader } from "./channel-header";

const noop = vi.fn();
const CHANNEL = { id: "c1", name: "要確認", symbol: "tray.full" };

describe("ChannelHeader", () => {
  it("shows the channel name without item or query counts", () => {
    const text = textOf(
      renderHtml(
        <ChannelHeader
          activityOpen
          channel={CHANNEL}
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
        channel={CHANNEL}
        onEditChannel={noop}
        onToggleActivity={noop}
        unreadCount={4}
      />
    );
    expect(html).toContain('aria-label="アクティビティを表示"');
    expect(textOf(html)).toContain("4");
  });
});
