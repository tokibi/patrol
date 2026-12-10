import { describe, expect, it, vi } from "vitest";

import type { StatusView } from "../../shared/core";
import { renderHtml, textOf } from "../../shared/ui/render-text";
import { StatusBanner } from "./status-banner";

const noop = vi.fn();

const renderBanner = (status: StatusView) =>
  renderHtml(<StatusBanner onRefresh={noop} status={status} />);

describe("StatusBanner", () => {
  it("shows nothing while the status is ok or still setting up", () => {
    expect(renderBanner({ kind: "ok" })).not.toContain("<output");
    expect(renderBanner({ kind: "settingUp" })).not.toContain("<output");
  });

  it("tells the user to log in again on an auth error, with the command and retry", () => {
    const html = renderBanner({ kind: "authError" });
    expect(textOf(html)).toContain("GitHub の認証が切れています");
    expect(textOf(html)).toContain("gh auth login");
    expect(textOf(html)).toContain("$ gh auth login");
    expect(html).toContain('title="クリックしてコマンドをコピー"');
    expect(textOf(html)).toContain("再試行");
  });

  it("says the network is down without lighting it up", () => {
    const html = renderBanner({ kind: "networkError" });
    expect(textOf(html)).toContain("オフライン");
    expect(textOf(html)).toContain("前回の取得結果を表示しています");
    expect(textOf(html)).toContain("再試行");
    expect(textOf(html)).not.toContain("gh auth login");
  });

  it("gives the time the rate limit ends when it is known", () => {
    const withTime = renderBanner({
      kind: "rateLimited",
      until: "2026-12-09T05:30:00Z",
    });
    expect(textOf(withTime)).toMatch(/\d{1,2}:30に自動で再開します/u);
    expect(textOf(withTime)).not.toContain("再試行");
    const without = renderBanner({ kind: "rateLimited", until: null });
    expect(textOf(without)).toContain("API レート制限中");
    expect(textOf(without)).toContain("しばらく待ってから自動で再開します");
  });
});
