import { expect, test } from "@playwright/test";
import type { Page } from "@playwright/test";

import { coreViewState } from "./core-state.ts";
import { dispatched, openedUrls, setView, showPanel } from "./panel.ts";

/** 6b0 のフィクスチャが入るまでは、スパイクの合成データを使う */
const FIXTURE = "spike/tauri/ui/demo-fixture.json";
/** フィクスチャの `demoNow`(Swiftの参照日からの秒数818478000)に当たるUNIX時刻(ms) */
const NOW_MS = (818_478_000 + 978_307_200) * 1000;

test.describe("render", () => {
  for (const scheme of ["light", "dark"] as const) {
    test(`the demo data in ${scheme} mode`, async ({ page }, testInfo) => {
      await page.emulateMedia({ colorScheme: scheme });
      const view = coreViewState(FIXTURE);
      await showPanel(page, view, NOW_MS);

      await expect(page.getByText("レビュー依頼").first()).toBeVisible();
      await expect(page.getByText("アクティビティ")).toBeVisible();
      await testInfo.attach(`panel-${scheme}`, {
        body: await page.screenshot(),
        contentType: "image/png",
      });
    });
  }

  test("is as wide as the core's layout says", async ({ page }) => {
    const view = coreViewState(FIXTURE);
    await showPanel(page, view, NOW_MS);
    const width = await page.evaluate(
      () => document.documentElement.clientWidth
    );
    expect(width).toBe(Math.ceil(view.layout.panelWidth));
  });
});

const first = async <T>(page: Page, read: () => Promise<T[]>) => {
  const [action] = await read();
  return action;
};

test.describe("operations", () => {
  test("clicking a channel selects it", async ({ page }) => {
    await showPanel(page, coreViewState(FIXTURE), NOW_MS);
    await page.getByRole("button", { name: "メンテナンスを選択" }).click();
    expect(await first(page, () => dispatched(page))).toMatchObject({
      type: "selectChannel",
    });
  });

  test("clicking a query in the sidebar jumps to it", async ({ page }) => {
    await showPanel(page, coreViewState(FIXTURE), NOW_MS);
    await page.getByRole("button", { name: "レビュー依頼へ移動" }).click();
    expect(await first(page, () => dispatched(page))).toMatchObject({
      type: "jumpToQuery",
    });
  });

  test("clicking a query's heading folds it", async ({ page }) => {
    await showPanel(page, coreViewState(FIXTURE), NOW_MS);
    await page.getByRole("button", { name: "レビュー依頼を開閉" }).click();
    expect(await first(page, () => dispatched(page))).toMatchObject({
      type: "toggleQueryCollapsed",
    });
  });

  test("clicking a pull request's row opens its checks, and its link opens the browser instead", async ({
    page,
  }) => {
    await showPanel(page, coreViewState(FIXTURE), NOW_MS);
    const toggles = page.getByRole("button", { name: "checkの一覧を開閉" });
    await toggles.first().click({ position: { x: 5, y: 5 }, timeout: 5000 });
    expect(await dispatched(page)).toEqual([
      expect.objectContaining({ type: "toggleChecks" }),
    ]);

    await page.getByRole("link").first().click();
    expect(await openedUrls(page)).toHaveLength(1);
    expect(await dispatched(page)).toHaveLength(1);
  });

  test("tabs and the hide button reach the core", async ({ page }) => {
    await showPanel(page, coreViewState(FIXTURE), NOW_MS);
    await page.getByRole("button", { name: /^アーカイブ/u }).click();
    await page.getByRole("button", { name: "アクティビティを隠す" }).click();
    expect(await dispatched(page)).toEqual([
      { type: "setActivityTab", tab: "archived" },
      { type: "toggleActivity" },
    ]);
  });

  test("dragging a pane handle reports the whole movement, then the end", async ({
    page,
  }) => {
    await showPanel(page, coreViewState(FIXTURE), NOW_MS);
    const box = await page
      .locator('[data-pane-handle="sidebarFeed"]')
      .boundingBox();
    if (!box) {
      throw new Error("the handle is on the screen");
    }
    const x = box.x + box.width / 2;
    const y = box.y + 200;
    await page.mouse.move(x, y);
    await page.mouse.down();
    await page.mouse.move(x + 20, y, { steps: 4 });
    await page.mouse.move(x + 40, y, { steps: 4 });
    await page.mouse.up();

    const actions = await dispatched(page);
    expect(actions.at(-1)).toEqual({ type: "endPaneDrag" });
    expect(actions.at(-2)).toEqual({
      type: "dragPane",
      handle: "sidebarFeed",
      dx: 40,
    });
  });

  test("dragging a query onto another sends where it landed", async ({
    page,
  }) => {
    const view = coreViewState(FIXTURE);
    await showPanel(page, view, NOW_MS);
    const mine = await page
      .getByRole("button", { name: "自分のPRへ移動" })
      .boundingBox();
    const review = await page
      .getByRole("button", { name: "レビュー依頼へ移動" })
      .boundingBox();
    if (!(mine && review)) {
      throw new Error("both rows are on the screen");
    }
    const x = mine.x + 60;
    await page.mouse.move(x, mine.y + mine.height / 2);
    await page.mouse.down();
    await page.mouse.move(x, review.y + 3, { steps: 8 });
    await page.mouse.up();

    const actions = await dispatched(page);
    expect(actions).toHaveLength(1);
    expect(actions[0]).toMatchObject({
      type: "moveQuery",
      target: { type: "query", after: false },
    });
    // ドラッグの直後のクリックは、ジャンプにならない
    expect(actions.some((action) => action.type === "jumpToQuery")).toBe(false);
  });

  test("a jump target scrolls the feed, then is cleared", async ({ page }) => {
    const view = coreViewState(FIXTURE, [
      {
        type: "jumpToQuery",
        queryId: "00000000-0000-4000-8000-000000000202",
      },
    ]);
    await showPanel(page, view, NOW_MS);
    await expect
      .poll(() => dispatched(page))
      .toContainEqual({ type: "clearJumpTarget" });
  });
});

test.describe("states the core can be in", () => {
  test("shows settings and dialogs as placeholders", async ({ page }) => {
    await showPanel(
      page,
      coreViewState(FIXTURE, [{ type: "openSettings" }]),
      NOW_MS
    );
    await expect(page.getByText("設定（フェーズ7で実装）")).toBeVisible();
    await setView(
      page,
      coreViewState(FIXTURE, [
        {
          type: "openChannelEditor",
          channelId: "00000000-0000-4000-8000-000000000101",
        },
      ])
    );
    await expect(page.getByText(/ダイアログ/u)).toBeVisible();
  });
});
