import { describe, expect, it, vi } from "vitest";

import type { StatusView, ViewState } from "../../shared/core";
import { sampleViewState } from "../../shared/core/test-view-state";
import { renderHtml, textOf } from "../../shared/ui/render-text";
import { Sidebar } from "./sidebar";

const noop = vi.fn();
const OK: StatusView = { kind: "ok" };

const renderView = (view: ViewState, status: StatusView) =>
  renderHtml(
    <Sidebar
      onAddChannel={noop}
      onAddQuery={noop}
      onEditChannel={noop}
      onEditQuery={noop}
      onJumpToQuery={noop}
      onMoveChannel={noop}
      onMoveQuery={noop}
      onRefresh={noop}
      onSelectChannel={noop}
      onToggleGroup={noop}
      onToggleSettings={noop}
      status={status}
      view={view.sidebar}
      width={view.layout.sidebarWidth}
    />
  );

const renderStatus = (status: StatusView) =>
  renderView(sampleViewState(), status);

describe("Sidebar", () => {
  it("lists every channel and the queries of the expanded ones", () => {
    const text = textOf(renderStatus(OK));
    expect(text).toContain("要確認");
    expect(text).toContain("メンテナンス");
    expect(text).toContain("レビュー依頼");
    expect(text).toContain("自分のPR");
  });

  it("hides the queries of a collapsed group", () => {
    const view = sampleViewState();
    const [first] = view.sidebar.groups;
    if (first) {
      first.collapsed = true;
    }
    expect(textOf(renderView(view, OK))).not.toContain("レビュー依頼");
  });

  it("shows the item count of a query, and nothing for an empty one", () => {
    const html = renderStatus(OK);
    expect(html).toContain(">2</span>");
    expect(html).not.toContain(">0</span>");
  });

  it("marks a query whose host failed with the host's message", () => {
    expect(renderStatus(OK)).toContain('title="接続エラー"');
  });

  it("shows the selected channel in semibold and the others in medium", () => {
    const html = renderStatus(OK);
    expect(html).toMatch(/font-semibold[^>]*>要確認/u);
    expect(html).toMatch(/font-medium[^>]*>メンテナンス/u);
  });

  it("offers + on the channel row only while queries can be added", () => {
    expect(renderStatus(OK)).toContain("このチャンネルにクエリを追加");
    const view = sampleViewState();
    view.sidebar.canAddQuery = false;
    expect(renderView(view, OK)).not.toContain("このチャンネルにクエリを追加");
  });

  it("gives the unaffiliated group a name but no actions", () => {
    const view = sampleViewState();
    view.sidebar.groups = [
      {
        group: { type: "unaffiliated" },
        channel: null,
        selected: false,
        collapsed: false,
        queries: [],
      },
    ];
    const html = renderView(view, OK);
    expect(textOf(html)).toContain("不明なチャンネル");
    expect(html).not.toContain("チャンネル設定");
    expect(html).not.toContain("を選択");
  });
});

describe("status card", () => {
  it("shows nothing while the status is ok or still setting up", () => {
    expect(renderStatus(OK)).not.toContain("<output");
    expect(renderStatus({ kind: "settingUp" })).not.toContain("<output");
  });

  it("tells the user to log in again on an auth error, in red", () => {
    const html = renderStatus({ kind: "authError" });
    expect(textOf(html)).toContain("gh auth login");
    expect(html).toContain("bg-critical/10");
  });

  it("says the network is down without lighting it up", () => {
    const html = renderStatus({ kind: "networkError" });
    expect(textOf(html)).toContain(
      "オフラインのため、前回の取得結果を表示しています"
    );
    expect(html).toContain("bg-ink-secondary/10");
  });

  it("gives the time the rate limit ends when it is known", () => {
    const withTime = renderStatus({
      kind: "rateLimited",
      until: "2026-12-09T05:30:00Z",
    });
    expect(textOf(withTime)).toMatch(/レート制限中\(\d{1,2}:30に再開\)/u);
    expect(withTime).toContain("bg-caution/10");
    const without = renderStatus({ kind: "rateLimited", until: null });
    expect(textOf(without)).toContain("レート制限中");
    expect(textOf(without)).not.toContain("再開");
  });
});
