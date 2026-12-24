import { expect, test } from "@playwright/test";
import type { Page } from "@playwright/test";

import type { Action } from "../src/ui/shared/core/generated/Action.ts";
import { coreMenuBar, coreViewState } from "./core-state.ts";
import { CHANNEL_MAINTENANCE, QUERY_REVIEW } from "./dialog-states.ts";
import { dispatched, frameWidth, openedUrls, showPanel } from "./panel.ts";
import { writeFramedPanel } from "./readme-frame.ts";
import { STORY_STATES } from "./story-states.ts";

/** Until the 6b0 fixture lands, this uses synthetic data from the spike */
const FIXTURE = "e2e/fixtures/demo-fixture.json";
/** The UNIX time (ms) that matches the fixture's `demoNow` (818478000 seconds from the Swift reference date) */
const NOW_MS = (818_478_000 + 978_307_200) * 1000;

test.describe("render", () => {
  for (const scheme of ["light", "dark"] as const) {
    test(`the demo data in ${scheme} mode`, async ({ page }, testInfo) => {
      await page.emulateMedia({ colorScheme: scheme });
      const view = coreViewState(FIXTURE);
      await showPanel(page, view, NOW_MS);

      await expect(page.getByText("レビュー依頼").first()).toBeVisible();
      await expect(
        page.getByRole("region", { name: "アクティビティ" })
      ).toBeVisible();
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
    expect(width).toBe(frameWidth(view));
  });

  test("the standard style lets the feed take the width the user gives it", async ({
    page,
  }) => {
    const view = coreViewState(FIXTURE, [
      { type: "setWindowStyle", style: "standard" },
    ]);
    expect(view.layout.frame.type).toBe("standard");
    await showPanel(page, view, NOW_MS);
    const feedWidth = () =>
      page
        .getByRole("region", { name: "アクティビティ" })
        .locator("xpath=preceding-sibling::section[1]")
        .evaluate((feed) => feed.getBoundingClientRect().width);
    const narrow = await feedWidth();

    await page.setViewportSize({ width: frameWidth(view) + 200, height: 600 });

    expect(await feedWidth()).toBe(narrow + 200);
  });
});

const first = async <T>(page: Page, read: () => Promise<T[]>) => {
  const [action] = await read();
  return action;
};

/** Has the core build the states in `story-states.ts` and displays them */
const showStatus = (page: Page, name: string, then: Action[] = []) => {
  const state = STORY_STATES.find((candidate) => candidate.name === name);
  if (!state) {
    throw new Error(`no state ${name}`);
  }
  return showPanel(
    page,
    coreViewState(FIXTURE, [...state.actions, ...then], state.patch),
    NOW_MS
  );
};

test.describe("the status banner", () => {
  for (const name of ["panel-auth-error", "panel-network-error"]) {
    test(`retry asks the core to refresh (${name})`, async ({ page }) => {
      await showStatus(page, name);
      await page.getByRole("button", { name: "再試行" }).click();
      expect(await dispatched(page)).toEqual([{ type: "refreshNow" }]);
    });
  }

  test("there is no retry while the rate limit lasts", async ({ page }) => {
    await showStatus(page, "panel-rate-limited");
    await expect(page.getByRole("status")).toContainText("APIレート制限中");
    await expect(page.getByRole("button", { name: "再試行" })).toHaveCount(0);
  });

  test("stays in view on the settings screen", async ({ page }) => {
    await showStatus(page, "panel-auth-error", [{ type: "openSettings" }]);
    await expect(page.getByText("ログイン時に自動起動")).toBeVisible();
    await expect(page.getByRole("status")).toContainText(
      "GitHubの認証が切れています"
    );
  });
});

test.describe("operations", () => {
  test("command-Q asks the core to quit, other command keys do not", async ({
    page,
  }) => {
    await showPanel(page, coreViewState(FIXTURE), NOW_MS);
    await page.keyboard.press("Meta+KeyW");
    await page.keyboard.press("Meta+Shift+KeyQ");
    await page.keyboard.press("KeyQ");
    expect(await dispatched(page)).toEqual([]);

    await page.keyboard.press("Meta+KeyQ");
    expect(await dispatched(page)).toEqual([{ type: "quit" }]);
  });

  test("Esc on the main screen asks the core to dismiss the panel", async ({
    page,
  }) => {
    await showPanel(page, coreViewState(FIXTURE), NOW_MS);
    // Wait until the key receiver (registered in an effect) is ready
    await page.waitForTimeout(250);
    await page.keyboard.press("Escape");
    expect(await dispatched(page)).toEqual([{ type: "dismiss" }]);
  });

  test("Esc on the settings screen goes back, and does not dismiss the panel", async ({
    page,
  }) => {
    await showPanel(
      page,
      coreViewState(FIXTURE, [{ type: "openSettings" }]),
      NOW_MS
    );
    await page.waitForTimeout(250);
    await page.keyboard.press("Escape");
    expect(await dispatched(page)).toEqual([{ type: "closeSettings" }]);
  });

  test("Esc with a dialog open closes the dialog, and does not dismiss the panel", async ({
    page,
  }) => {
    await showPanel(
      page,
      coreViewState(FIXTURE, [
        { type: "openQueryEditor", queryId: QUERY_REVIEW },
      ]),
      NOW_MS
    );
    await page.waitForTimeout(250);
    await page.keyboard.press("Escape");
    expect(await dispatched(page)).toEqual([{ type: "closeDialog" }]);
  });

  test("clicking a channel selects it", async ({ page }) => {
    await showPanel(page, coreViewState(FIXTURE), NOW_MS);
    await page.getByRole("button", { name: "メンテナンスを選択" }).click();
    expect(await first(page, () => dispatched(page))).toMatchObject({
      type: "selectChannel",
    });
  });

  test("a channel's checkbox, shown on hover, toggles it without selecting it", async ({
    page,
  }) => {
    await showPanel(page, coreViewState(FIXTURE), NOW_MS);
    await page.getByRole("button", { name: "メンテナンスを選択" }).hover();
    await page
      .getByRole("checkbox", { name: "メンテナンスをパネルに表示" })
      .click();
    expect(await dispatched(page)).toEqual([
      { type: "toggleChannel", channelId: CHANNEL_MAINTENANCE },
    ]);
  });

  test("dragging a channel by its checkbox reorders it and does not toggle it", async ({
    page,
  }) => {
    await showPanel(page, coreViewState(FIXTURE), NOW_MS);
    const from = await page
      .getByRole("checkbox", { name: "メンテナンスをパネルに表示" })
      .boundingBox();
    const to = await page
      .getByRole("button", { name: "要確認を選択" })
      .boundingBox();
    if (!(from && to)) {
      throw new Error("both rows are on the screen");
    }
    const x = from.x + from.width / 2;
    await page.mouse.move(x, from.y + from.height / 2);
    await page.mouse.down();
    await page.mouse.move(x, to.y + 3, { steps: 8 });
    await page.mouse.up();

    const actions = await dispatched(page);
    expect(actions).toEqual([
      expect.objectContaining({
        type: "moveChannel",
        channelId: CHANNEL_MAINTENANCE,
      }),
    ]);
  });

  test("two displayed channels both head their part of the feed", async ({
    page,
  }) => {
    await showStatus(page, "panel-two-channels");
    await expect(page.getByRole("heading", { name: "要確認" })).toBeVisible();
    await expect(
      page.getByRole("heading", { name: "メンテナンス" })
    ).toBeVisible();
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

  test("clicking a query's title opens its search in the browser and does not fold it", async ({
    page,
  }) => {
    await showPanel(page, coreViewState(FIXTURE), NOW_MS);
    await page.getByRole("link", { name: "レビュー依頼", exact: true }).click();
    await expect
      .poll(() => openedUrls(page))
      .toEqual([
        "https://github.com/pulls?q=is%3Aopen+is%3Apr+review-requested%3A%40me",
      ]);
    expect(await dispatched(page)).toEqual([]);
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

    await page.getByRole("link", { name: "acme/" }).first().click();
    await expect
      .poll(() => openedUrls(page))
      .toEqual([expect.stringContaining("https://github.com/acme/")]);
    expect(await dispatched(page)).toHaveLength(1);
  });

  test("an activity row shows its archive button on hover and archives only itself", async ({
    page,
  }) => {
    await showPanel(page, coreViewState(FIXTURE), NOW_MS);
    const row = page
      .getByRole("region", { name: "アクティビティ" })
      .locator(".group\\/row")
      .first();
    const archive = row.getByRole("button", { name: "アーカイブ" });
    await expect(archive).toBeHidden();

    await row.hover();
    await archive.click();
    expect(await dispatched(page)).toEqual([
      { type: "archiveTimelineEntry", id: expect.any(String) },
    ]);
  });

  for (const [name, locate] of [
    [
      "activity",
      (page: Page) =>
        page
          .getByRole("region", { name: "アクティビティ" })
          .locator("[data-scroll-area]"),
    ],
    [
      "feed",
      (page: Page) =>
        page.locator("[data-scroll-area]", {
          has: page.locator("[data-jump]"),
        }),
    ],
  ] as const) {
    test(`the scroll thumb of the ${name} appears near the edge and can be dragged`, async ({
      page,
    }) => {
      await showPanel(page, coreViewState(FIXTURE), NOW_MS);
      const area = locate(page);
      const box = await area.boundingBox();
      if (!box) {
        throw new Error("the scroll area is on the screen");
      }
      const thumb = area.locator("[data-scroll-thumb]");
      // When the pointer reaches the right edge, the thumb appears. The pane-width handle covers the right 8px of the feed, so the thumb is inside that
      await page.mouse.move(box.x + box.width - 12, box.y + box.height / 2);
      await expect(thumb).toHaveAttribute("data-on", "true");
      const thumbBox = await thumb.boundingBox();
      if (!thumbBox) {
        throw new Error("the thumb is on the screen");
      }
      const x = thumbBox.x + thumbBox.width / 2;
      const y = thumbBox.y + thumbBox.height / 2;
      await page.mouse.move(x, y);
      await page.mouse.down();
      await page.mouse.move(x, y + 60, { steps: 4 });
      await page.mouse.up();
      const scrollTop = await area
        .locator(":scope > div")
        .first()
        .evaluate((element) => element.scrollTop);
      expect(scrollTop).toBeGreaterThan(0);
    });
  }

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
    // A click right after a drag does not jump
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

test.describe("README screenshots", () => {
  test.skip(!process.env.PATROL_README_SCREENSHOTS, "pnpm screenshots で撮る");

  for (const locale of ["en", "ja"] as const) {
    for (const scheme of ["light", "dark"] as const) {
      test(`the panel in ${locale}, ${scheme}`, async ({ page }) => {
        const fixture = `e2e/fixtures/readme-${locale}.json`;
        await page.emulateMedia({ colorScheme: scheme });
        await showPanel(page, coreViewState(fixture), NOW_MS);
        await page.waitForLoadState("networkidle");
        await page.evaluate(() => document.fonts.ready);
        // Matches the diagram names (`queries-and-channels-light.svg`, `...-ja-light.svg`)
        const name = locale === "en" ? scheme : `ja-${scheme}`;
        await writeFramedPanel(page, {
          panel: await page.screenshot(),
          scheme,
          segments: coreMenuBar(fixture),
          path: `docs/images/panel-${name}.webp`,
        });
      });
    }
  }
});
