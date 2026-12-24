import { describe, expect, it, vi } from "vitest";

import type { ViewState } from "../../shared/core";
import { sampleViewState } from "../../shared/core/test-view-state";
import { renderHtml, textOf } from "../../shared/ui/render-text";
import { Sidebar } from "./sidebar";

const noop = vi.fn();

const renderView = (view: ViewState) =>
  renderHtml(
    <Sidebar
      lastUpdated={view.lastUpdated}
      onAddChannel={noop}
      onAddQuery={noop}
      onEditChannel={noop}
      onEditQuery={noop}
      onJumpToQuery={noop}
      onMoveChannel={noop}
      onMoveQuery={noop}
      onRefresh={noop}
      onSelectChannel={noop}
      onToggleChannel={noop}
      onToggleGroup={noop}
      onToggleSettings={noop}
      view={view.sidebar}
      width={view.layout.sidebarWidth}
    />
  );

describe("Sidebar", () => {
  it("lists every channel and the queries of the expanded ones", () => {
    const text = textOf(renderView(sampleViewState()));
    expect(text).toContain("要確認");
    expect(text).toContain("メンテナンス");
    expect(text).toContain("レビュー依頼");
    expect(text).toContain("自分のPR");
  });

  it("puts the buttons below the channels, without the app name or the logo", () => {
    const html = renderView(sampleViewState());
    expect(textOf(html)).not.toContain("Patrol");
    expect(html).not.toContain("logo-mark");
    expect(html.indexOf('aria-label="設定"')).toBeGreaterThan(
      html.indexOf("メンテナンス")
    );
  });

  it("labels the add-channel button and puts it before the refresh and settings icons", () => {
    const html = renderView(sampleViewState());
    expect(textOf(html)).toContain("チャンネルを追加");
    const add = html.indexOf(">チャンネルを追加<");
    // The rows above use these symbols too, so the bar's are the last ones
    const refresh = html.lastIndexOf("arrow.clockwise");
    expect(add).toBeGreaterThan(-1);
    expect(add).toBeLessThan(refresh);
    expect(refresh).toBeLessThan(html.lastIndexOf("gearshape"));
  });

  it("hides the queries of a collapsed group and rolls up the count", () => {
    const view = sampleViewState();
    const [first] = view.sidebar.groups;
    if (first) {
      first.collapsed = true;
    }
    const html = renderView(view);
    expect(textOf(html)).not.toContain("レビュー依頼");
    expect(html).toContain(">2</span>");
  });

  it("shows the item count of a query, and nothing for an empty one", () => {
    const html = renderView(sampleViewState());
    expect(html).toContain(">2</span>");
    expect(html).not.toContain(">0</span>");
  });

  it("marks a query whose host failed with the host's message", () => {
    expect(renderView(sampleViewState())).toContain('title="接続エラー"');
  });

  it("marks only the selected channel as the current one", () => {
    const html = renderView(sampleViewState());
    expect(html).toMatch(/<button[^>]*aria-current="true"[^>]*要確認を選択/u);
    expect(html.match(/aria-current/gu)).toHaveLength(1);
  });

  it("offers a checkbox per channel, checked for the displayed ones", () => {
    const checkboxes =
      renderView(sampleViewState()).match(
        /<input[^>]*type="checkbox"[^>]*>/gu
      ) ?? [];
    expect(checkboxes).toHaveLength(2);
    expect(checkboxes[0]).toContain('checked=""');
    expect(checkboxes[0]).toContain('aria-label="要確認をパネルに表示"');
    expect(checkboxes[1]).not.toContain('checked=""');
    expect(checkboxes[1]).toContain('aria-label="メンテナンスをパネルに表示"');
  });

  it("keeps the checkboxes checked while the settings row is selected", () => {
    const view = sampleViewState();
    view.sidebar.settingsSelected = true;
    const html = renderView(view);
    expect(html).toContain('checked=""');
    expect(html).not.toContain("aria-current");
  });

  it("offers + on the channel row only while queries can be added", () => {
    expect(renderView(sampleViewState())).toContain(
      "このチャンネルにクエリを追加"
    );
    const view = sampleViewState();
    view.sidebar.canAddQuery = false;
    expect(renderView(view)).not.toContain("このチャンネルにクエリを追加");
  });

  it("gives the unaffiliated group a name but no actions", () => {
    const view = sampleViewState();
    view.sidebar.groups = [
      {
        group: { type: "unaffiliated" },
        channel: null,
        selected: false,
        collapsed: false,
        itemCount: 0,
        queries: [],
      },
    ];
    const html = renderView(view);
    expect(textOf(html)).toContain("不明なチャンネル");
    expect(html).not.toContain("チャンネル設定");
    expect(html).not.toContain("を選択");
    expect(html).not.toContain('type="checkbox"');
  });

  it("includes the last updated time in the refresh button tooltip", () => {
    const html = renderView(sampleViewState());
    expect(html).toContain("今すぐ同期 · 最終更新");
  });
});
