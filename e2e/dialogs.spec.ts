import { expect, test } from "@playwright/test";
import type { Page } from "@playwright/test";

import type { Action } from "../src/ui/shared/core/generated/Action.ts";
import { coreViewState } from "./core-state.ts";
import {
  CHANNEL_MAINTENANCE,
  CHANNEL_REVIEW,
  DIALOG_STATES,
  FIXTURE,
  HOST_GHES,
  NOW_MS,
  QUERY_DEPENDABOT,
  QUERY_REVIEW,
} from "./dialog-states.ts";
import type { DialogState } from "./dialog-states.ts";
import { dispatched, setView, showPanel } from "./panel.ts";

const open = async (page: Page, actions: Action[]) => {
  await showPanel(page, coreViewState(FIXTURE, actions), NOW_MS);
  // Wait until the open animation (150ms) finishes
  await page.waitForTimeout(250);
};

const dialog = (page: Page) => page.getByRole("dialog");

/**
 * The dialog fits on screen. The frame does not overflow the screen, and the default button (Done, Delete and so on) stays inside the frame.
 * When the content is tall, the body scrolls and the footer stays visible
 */
const expectDialogFits = async (page: Page) => {
  const frame = dialog(page);
  if ((await frame.count()) === 0) {
    return;
  }
  const viewport = page.viewportSize();
  const box = await frame.boundingBox();
  if (!(viewport && box)) {
    throw new Error("the dialog and the viewport have a box");
  }
  expect(box.y).toBeGreaterThanOrEqual(0);
  expect(box.y + box.height).toBeLessThanOrEqual(viewport.height);
  expect(box.x).toBeGreaterThanOrEqual(0);
  expect(box.x + box.width).toBeLessThanOrEqual(viewport.width);
  const defaults = frame.locator("[data-default]");
  if ((await defaults.count()) === 0) {
    return;
  }
  const button = await defaults.first().boundingBox();
  if (!button) {
    throw new Error("the default button has a box");
  }
  expect(button.y).toBeGreaterThanOrEqual(box.y);
  expect(button.y + button.height).toBeLessThanOrEqual(box.y + box.height);
};

test.describe("every dialog and settings state, from the real core", () => {
  for (const scheme of ["light", "dark"] as const) {
    for (const state of DIALOG_STATES) {
      test(`${state.name} in ${scheme} mode`, async ({ page }, testInfo) => {
        await page.emulateMedia({ colorScheme: scheme });
        await showPanel(
          page,
          coreViewState(FIXTURE, state.actions, state.patch),
          NOW_MS
        );
        await expect(page.getByText(state.text).first()).toBeVisible();
        await page.waitForTimeout(250);
        await expectDialogFits(page);
        await testInfo.attach(`${state.name}-${scheme}`, {
          body: await page.screenshot(),
          contentType: "image/png",
        });
      });
    }
  }
});

test("a dialog taller than the panel scrolls its body and keeps the footer in view", async ({
  page,
}) => {
  const state = DIALOG_STATES.find((candidate) => candidate.name === "channel");
  if (!state) {
    throw new Error("no state channel");
  }
  await showPanel(page, coreViewState(FIXTURE, state.actions), NOW_MS);
  const width = page.viewportSize()?.width ?? 0;
  await page.setViewportSize({ width, height: 360 });
  await page.waitForTimeout(250);
  await expectDialogFits(page);
  await expect(page.getByRole("button", { name: "完了" })).toBeInViewport();
});

const only = (name: DialogState["name"]) => {
  const state = DIALOG_STATES.find((candidate) => candidate.name === name);
  if (!state) {
    throw new Error(`no state ${name}`);
  }
  return state.actions;
};

test.describe("the query editor", () => {
  test("each field sends one edit per change", async ({ page }) => {
    await open(page, only("query-form"));
    await page.getByRole("textbox", { name: "名前" }).fill("新しい名前");
    await page
      .getByRole("textbox", { name: "ラベル", exact: true })
      .fill("bug, need_review");
    await page.getByRole("textbox", { name: "除外ラベル" }).fill("wip");
    await page
      .getByRole("textbox", { name: "リポジトリ" })
      .fill("acme/widgets");

    expect(await dispatched(page)).toEqual([
      { type: "editQuery", edit: { type: "name", name: "新しい名前" } },
      {
        type: "editQuery",
        edit: { type: "includeLabels", text: "bug, need_review" },
      },
      { type: "editQuery", edit: { type: "excludeLabels", text: "wip" } },
      { type: "editQuery", edit: { type: "repo", repo: "acme/widgets" } },
    ]);
  });

  test("the pop-up buttons send the picked value", async ({ page }) => {
    await open(page, only("query-form"));
    await page.getByRole("button", { name: /^ホスト:/u }).click();
    await page.getByRole("menuitem", { name: "ghes.example.test" }).click();
    await page.getByRole("button", { name: /^チャンネル:/u }).click();
    await page.getByRole("menuitem", { name: "メンテナンス" }).click();
    await page.getByRole("button", { name: /^種別:/u }).click();
    await page.getByRole("menuitem", { name: "Issue" }).click();
    await page.getByRole("button", { name: /^対象:/u }).click();
    await page.getByRole("menuitem", { name: "指定なし" }).click();

    expect(await dispatched(page)).toEqual([
      { type: "editQuery", edit: { type: "host", hostId: HOST_GHES } },
      {
        type: "editQuery",
        edit: { type: "channel", channelId: CHANNEL_MAINTENANCE },
      },
      { type: "editQuery", edit: { type: "kind", kind: "issue" } },
      { type: "editQuery", edit: { type: "involvement", involvement: null } },
    ]);
  });

  test("picking github.com sends a null host", async ({ page }) => {
    await open(page, only("query-ghes"));
    await page.getByRole("button", { name: /^ホスト:/u }).click();
    await page.getByRole("menuitem", { name: "github.com" }).click();

    expect(await dispatched(page)).toEqual([
      { type: "editQuery", edit: { type: "host", hostId: null } },
    ]);
  });

  test("the pop-up menu opens over the selected item and the keyboard picks", async ({
    page,
  }) => {
    await open(page, only("query-form"));
    const button = page.getByRole("button", { name: /^種別:/u });
    await button.click();
    const selected = page.getByRole("menuitem", { name: "Pull Request" });
    await expect(selected).toContainText("✓");
    const buttonBox = await button.boundingBox();
    const itemBox = await selected.boundingBox();
    if (!(buttonBox && itemBox)) {
      throw new Error("both are on the screen");
    }
    // The selected item overlaps the button's value
    expect(
      Math.abs(
        itemBox.y + itemBox.height / 2 - (buttonBox.y + buttonBox.height / 2)
      )
    ).toBeLessThan(2);

    await page.keyboard.press("ArrowDown");
    await page.keyboard.press("Enter");

    expect(await dispatched(page)).toEqual([
      { type: "editQuery", edit: { type: "kind", kind: "issue" } },
    ]);
    await expect(page.getByRole("menu")).toHaveCount(0);
  });

  test("Esc closes the open menu first, and then the dialog", async ({
    page,
  }) => {
    await open(page, only("query-form"));
    await page.getByRole("button", { name: /^種別:/u }).click();

    await page.keyboard.press("Escape");
    await expect(page.getByRole("menu")).toHaveCount(0);
    expect(await dispatched(page)).toEqual([]);

    await page.keyboard.press("Escape");
    expect(await dispatched(page)).toEqual([{ type: "closeDialog" }]);
  });

  test("clicking outside the menu only closes it, even on the backdrop", async ({
    page,
  }) => {
    await open(page, only("query-form"));
    await page.getByRole("button", { name: /^種別:/u }).click();
    await expect(page.getByRole("menu")).toHaveCount(1);

    await page.mouse.click(8, 8);

    await expect(page.getByRole("menu")).toHaveCount(0);
    expect(await dispatched(page)).toEqual([]);
    // The next click goes through normally
    await page.getByRole("button", { name: "完了" }).click();
    expect(await dispatched(page)).toEqual([{ type: "closeDialog" }]);
  });

  test("the mode link switches between the form and the search string", async ({
    page,
  }) => {
    await open(page, only("query-form"));
    await page.getByRole("button", { name: "検索式を直接編集" }).click();
    await setView(page, coreViewState(FIXTURE, only("query-raw")));
    await page
      .getByRole("textbox", { name: "検索式" })
      .fill("is:open is:issue");
    await page.getByRole("button", { name: "フォームで編集" }).click();

    expect(await dispatched(page)).toEqual([
      { type: "editQuery", edit: { type: "mode", mode: "raw" } },
      {
        type: "editQuery",
        edit: { type: "searchQuery", text: "is:open is:issue" },
      },
      { type: "editQuery", edit: { type: "mode", mode: "form" } },
    ]);
  });

  test("shows the composed search string in the form mode only", async ({
    page,
  }) => {
    await open(page, only("query-form-filled"));
    await expect(dialog(page)).toContainText(
      "is:open is:issue label:bug label:need_review -label:wip repo:acme/widgets"
    );
    await setView(page, coreViewState(FIXTURE, only("query-raw")));
    await expect(dialog(page).getByTitle(/^is:open/u)).toHaveCount(0);
    await expect(dialog(page)).toContainText("GitHubの検索構文を利用できます");
  });

  test("the hint appears only when the core says so", async ({ page }) => {
    await open(page, only("query-raw"));
    await expect(dialog(page)).not.toContainText(
      "この検索式はフォームで表現できない"
    );
    await setView(page, coreViewState(FIXTURE, only("query-raw-hint")));
    await expect(dialog(page)).toContainText(
      "この検索式はフォームで表現できない"
    );
  });

  test("hides the host picker when there is only github.com", async ({
    page,
  }) => {
    await open(page, only("query-one-host"));
    await expect(page.getByRole("button", { name: /^ホスト:/u })).toHaveCount(
      0
    );
    await expect(
      page.getByRole("button", { name: /^チャンネル:/u })
    ).toHaveCount(1);
  });

  test("deleting takes two clicks, and the first is forgotten after 4 seconds", async ({
    page,
  }) => {
    await open(page, only("query-form"));
    await page.getByRole("button", { name: "削除...", exact: true }).click();
    expect(await dispatched(page)).toEqual([]);

    await page.clock.fastForward(4100);
    await expect(
      page.getByRole("button", { name: "削除...", exact: true })
    ).toBeVisible();
    await page.getByRole("button", { name: "削除...", exact: true }).click();
    await page.clock.fastForward(3000);
    expect(await dispatched(page)).toEqual([]);

    await page.getByRole("button", { name: "本当に削除する" }).click();
    expect(await dispatched(page)).toEqual([{ type: "deleteQuery" }]);
  });

  test("Return in the search string field presses done and adds no line break", async ({
    page,
  }) => {
    await open(page, only("query-raw"));
    await page.getByRole("textbox", { name: "検索式" }).focus();
    await page.keyboard.press("Enter");

    const actions = await dispatched(page);
    expect(actions).toEqual([{ type: "closeDialog" }]);
    expect(JSON.stringify(actions)).not.toContain("\\n");
  });

  test("the done button, Return, Esc, the close button and the backdrop all close it", async ({
    page,
  }) => {
    await open(page, only("query-form"));
    await page.getByRole("button", { name: "完了" }).click();
    await page.keyboard.press("Escape");
    await page.getByRole("button", { name: "閉じる" }).click();
    await page.mouse.click(8, 8);
    await page.getByRole("textbox", { name: "名前" }).focus();
    await page.keyboard.press("Enter");

    expect(await dispatched(page)).toEqual(
      Array.from({ length: 5 }, () => ({ type: "closeDialog" }))
    );
  });

  test("a dialog that the core closes goes away after its closing motion", async ({
    page,
  }) => {
    await open(page, only("query-form"));
    await setView(page, coreViewState(FIXTURE));
    await expect(dialog(page)).toHaveCount(0);
  });

  test("a query that cannot be edited as a form opens in the search string mode", async ({
    page,
  }) => {
    await open(page, [{ type: "openQueryEditor", queryId: QUERY_DEPENDABOT }]);
    await expect(page.getByRole("textbox", { name: "検索式" })).toHaveValue(
      "is:open is:pr author:app/dependabot"
    );
  });

  test("opens at the review query", async ({ page }) => {
    await open(page, [{ type: "openQueryEditor", queryId: QUERY_REVIEW }]);
    await expect(page.getByRole("textbox", { name: "名前" })).toHaveValue(
      "レビュー依頼"
    );
  });
});

test.describe("the channel editor", () => {
  test("edits the name, the symbol and the five toggles", async ({ page }) => {
    await open(page, only("channel"));
    await page.getByRole("textbox", { name: "名前" }).fill("確認");
    await page.getByRole("button", { name: "flame" }).click();
    await page.getByRole("switch", { name: "メニューバーに表示" }).click();
    await page.getByRole("switch", { name: "新しくマッチしたら通知" }).click();
    await page
      .getByRole("switch", { name: "チェック失敗・回復で通知" })
      .click();
    await page.getByRole("switch", { name: "承認・要修正で通知" }).click();
    await page.getByRole("switch", { name: "新しいコメントで通知" }).click();

    expect(await dispatched(page)).toEqual([
      { type: "editChannel", edit: { type: "name", name: "確認" } },
      { type: "editChannel", edit: { type: "symbol", symbol: "flame" } },
      { type: "editChannel", edit: { type: "showsInMenuBar", enabled: false } },
      {
        type: "editChannel",
        edit: { type: "notifyOnNewMatch", enabled: false },
      },
      {
        type: "editChannel",
        edit: { type: "notifyOnCiChange", enabled: false },
      },
      {
        type: "editChannel",
        edit: { type: "notifyOnReviewDecision", enabled: false },
      },
      {
        type: "editChannel",
        edit: { type: "notifyOnNewComment", enabled: false },
      },
    ]);
  });

  test("shows the 32 symbols with the current one pressed", async ({
    page,
  }) => {
    await open(page, only("channel"));
    await expect(dialog(page).locator(".palette-cell")).toHaveCount(32);
    await expect(
      page.getByRole("button", { name: "tray.full" })
    ).toHaveAttribute("aria-pressed", "true");
    await expect(
      page.getByRole("switch", { name: "メニューバーに表示" })
    ).toHaveAttribute("aria-checked", "true");
  });

  test("a channel with no queries is deleted by two clicks", async ({
    page,
  }) => {
    await open(page, only("channel-new"));
    await page.getByRole("button", { name: "削除...", exact: true }).click();
    expect(await dispatched(page)).toEqual([]);
    await page.getByRole("button", { name: "本当に削除する" }).click();
    expect(await dispatched(page)).toEqual([{ type: "deleteChannel" }]);
  });

  test("a channel with queries begins the delete, and then asks for a destination", async ({
    page,
  }) => {
    await open(page, only("channel"));
    await page.getByRole("button", { name: "削除...", exact: true }).click();
    expect(await dispatched(page)).toEqual([{ type: "beginChannelDelete" }]);

    await setView(page, coreViewState(FIXTURE, only("channel-delete-choose")));
    await expect(dialog(page)).toContainText("クエリ2件の移動先");
    await expect(
      page.getByRole("button", { name: "移動して削除" })
    ).toBeDisabled();
    await expect(page.getByRole("button", { name: "完了" })).toHaveCount(0);
    await page.getByRole("button", { name: /^移動先:/u }).click();
    await page.getByRole("menuitem", { name: "メンテナンス" }).click();
    expect(await dispatched(page)).toEqual([
      { type: "beginChannelDelete" },
      { type: "chooseDeleteDestination", channelId: CHANNEL_MAINTENANCE },
    ]);

    await setView(page, coreViewState(FIXTURE, only("channel-delete-chosen")));
    await page.getByRole("button", { name: "移動して削除" }).click();
    await page.getByRole("button", { name: "キャンセル" }).click();
    const actions = await dispatched(page);
    expect(actions.slice(2)).toEqual([
      { type: "deleteChannel" },
      { type: "cancelChannelDelete" },
    ]);
  });

  test("choosing 'select' again sends a null destination", async ({ page }) => {
    await open(page, only("channel-delete-chosen"));
    await page.getByRole("button", { name: /^移動先:/u }).click();
    await page.getByRole("menuitem", { name: "選択してください" }).click();
    expect(await dispatched(page)).toEqual([
      { type: "chooseDeleteDestination", channelId: null },
    ]);
  });

  test("Return does nothing while choosing a destination, and Esc still closes", async ({
    page,
  }) => {
    await open(page, only("channel-delete-chosen"));
    await page.getByRole("textbox", { name: "名前" }).focus();
    await page.keyboard.press("Enter");
    expect(await dispatched(page)).toEqual([]);
    await page.keyboard.press("Escape");
    expect(await dispatched(page)).toEqual([{ type: "closeDialog" }]);
  });

  test("cannot begin a delete when there is no other channel", async ({
    page,
  }) => {
    const blocked = DIALOG_STATES.find(
      (state) => state.name === "channel-delete-blocked"
    );
    await showPanel(
      page,
      coreViewState(FIXTURE, blocked?.actions, blocked?.patch),
      NOW_MS
    );
    await expect(
      page.getByRole("button", { name: "削除...", exact: true })
    ).toBeDisabled();
  });

  test("the done button closes it", async ({ page }) => {
    await open(page, [
      { type: "openChannelEditor", channelId: CHANNEL_REVIEW },
    ]);
    await page.getByRole("button", { name: "完了" }).click();
    expect(await dispatched(page)).toEqual([{ type: "closeDialog" }]);
  });
});

test.describe("the confirmation and the notices", () => {
  test("replace, with Return as the default", async ({ page }) => {
    await open(page, only("import-confirm"));
    await expect(dialog(page)).toContainText(
      "ファイル内のチャンネル1件とクエリ2件で置き換えます"
    );
    await page.keyboard.press("Enter");
    await page.getByRole("button", { name: "置き換える" }).click();
    expect(await dispatched(page)).toEqual([
      { type: "confirmImport" },
      { type: "confirmImport" },
    ]);
  });

  test("cancel and Esc close it without importing", async ({ page }) => {
    await open(page, only("import-confirm"));
    await page.getByRole("button", { name: "キャンセル" }).click();
    await page.keyboard.press("Escape");
    expect(await dispatched(page)).toEqual([
      { type: "closeDialog" },
      { type: "closeDialog" },
    ]);
  });

  test("lists no hosts when the file adds none", async ({ page }) => {
    await open(page, only("import-confirm-no-hosts"));
    await expect(dialog(page)).not.toContainText("次のホストが追加されます");
  });

  test("a notice has its own title per kind and closes with OK, Return or Esc", async ({
    page,
  }) => {
    await open(page, only("notice-write-failed"));
    await expect(dialog(page)).toContainText("ファイルを保存できませんでした");
    await expect(dialog(page)).toContainText("権限がありません");
    await page.getByRole("button", { name: "OK" }).click();
    await page.keyboard.press("Enter");
    await page.keyboard.press("Escape");
    expect(await dispatched(page)).toEqual(
      Array.from({ length: 3 }, () => ({ type: "closeDialog" }))
    );
    await setView(page, coreViewState(FIXTURE, only("notice-export-failed")));
    await expect(dialog(page)).toContainText("設定を書き出せません");
  });
});
