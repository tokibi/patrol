import { describe, expect, it, vi } from "vitest";

import { sampleViewState } from "../../shared/core/test-view-state";
import { renderHtml, textOf } from "../../shared/ui/render-text";
import { Panel } from "./panel-page";

vi.mock("../../shared/core", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../shared/core")>()),
  dispatch: vi.fn(),
}));

describe("Panel", () => {
  it("is as wide as the core says in the menu bar panel", () => {
    const view = sampleViewState();
    view.layout.frame = { type: "panel", feedWidth: 390, panelWidth: 1010 };
    expect(renderHtml(<Panel view={view} />)).toContain("width:1010px");
  });

  it("has the edge handles and no drag region in the menu bar panel", () => {
    const html = renderHtml(<Panel view={sampleViewState()} />);
    expect(html).not.toContain("data-tauri-drag-region");
    expect(html).toContain("rounded-panel");
  });

  it("fills the window and leaves a drag region at the top in a regular window", () => {
    const view = sampleViewState();
    view.layout.frame = { type: "window", minWidth: 907 };
    const html = renderHtml(<Panel view={view} />);
    expect(html).toContain("data-tauri-drag-region");
    expect(html).not.toContain("rounded-panel");
    expect(html).not.toContain("width:997px");
    expect(textOf(html)).toContain("acme/widgets");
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
        displayMode: "panel",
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

  it.each([
    {
      displayMode: "panel" as const,
      shown: ["パネルの表示 / 非表示", "メニューバーパネルを開閉できます"],
      label: "パネルの表示/非表示のショートカット",
      hidden: "ウィンドウの表示",
    },
    {
      displayMode: "window" as const,
      shown: [
        "ウィンドウの表示 / 非表示",
        "Patrolのウィンドウを表示 / 非表示にできます",
      ],
      label: "ウィンドウの表示/非表示のショートカット",
      hidden: "パネルの表示",
    },
  ])(
    "words the shortcut row for the $displayMode display mode",
    ({ displayMode, shown, label, hidden }) => {
      const view = sampleViewState();
      view.screen = {
        type: "settings",
        settings: {
          language: "system",
          displayMode,
          launchAtLogin: false,
          shortcut: null,
          recordingShortcut: false,
          hosts: [],
          pollIntervalChoices: [60],
          addHost: { type: "closed" },
          yaml: { type: "current", text: "version: 1\n" },
        },
      };
      const html = renderHtml(<Panel view={view} />);
      for (const text of shown) {
        expect(textOf(html)).toContain(text);
      }
      expect(textOf(html)).not.toContain(hidden);
      expect(html).toContain(`aria-label="${label}"`);
    }
  );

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
