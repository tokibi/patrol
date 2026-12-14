import { describe, expect, it, vi } from "vitest";

import { sampleViewState } from "../../shared/core/test-view-state";
import { renderHtml, textOf } from "../../shared/ui/render-text";
import { Panel } from "./panel-page";

vi.mock("../../shared/core", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../shared/core")>()),
  dispatch: vi.fn(),
}));

describe("Panel", () => {
  it("is as wide as the core says", () => {
    const view = sampleViewState();
    view.layout.panelWidth = 1010;
    expect(renderHtml(<Panel view={view} />)).toContain("width:1010px");
  });

  it("shows the sidebar, the feed and the activity side by side", () => {
    const text = textOf(renderHtml(<Panel view={sampleViewState()} />));
    expect(text).toContain("メンテナンス");
    expect(text).toContain("acme/widgets");
    expect(text).toContain("未読");
  });

  it("drops the activity pane and its handle when the core hides it", () => {
    const view = sampleViewState();
    if (view.screen.type === "main") {
      view.screen.activity = null;
    }
    const html = renderHtml(<Panel view={view} />);
    expect(textOf(html)).not.toContain("未読");
  });

  it("replaces the card with the settings pane while settings are open", () => {
    const view = sampleViewState();
    view.screen = {
      type: "settings",
      settings: {
        language: "system",
        launchAtLogin: false,
        shortcut: null,
        recordingShortcut: false,
        hosts: [],
        pollIntervalChoices: [60],
        addHost: { type: "closed" },
        yaml: { type: "current", text: "version: 1\n" },
      },
    };
    expect(textOf(renderHtml(<Panel view={view} />))).toContain(
      "ログイン時に自動起動"
    );
  });

  it("covers the panel with the dialog the core opened", () => {
    const view = sampleViewState();
    view.dialog = {
      type: "notice",
      notice: { type: "fileReadFailed", message: "x" },
    };
    expect(textOf(renderHtml(<Panel view={view} />))).toContain(
      "設定ファイルを読み込めません"
    );
  });
});
