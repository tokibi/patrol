import { expect, test } from "@playwright/test";

import { coreViewState } from "./core-state.ts";
import { DIALOG_STATES, FIXTURE, NOW_MS } from "./dialog-states.ts";
import { dispatched, showPanel } from "./panel.ts";

/** A channel with no notifications that has a query that failed to fetch */
const CHANNEL_MUTED = "00000000-0000-4000-8000-000000000103";
const OPEN_SETTINGS = { type: "openSettings" } as const;
const EN = { systemLocale: "en" };

const dialogActions = (name: string) => {
  const state = DIALOG_STATES.find((candidate) => candidate.name === name);
  if (!state) {
    throw new Error(`no state ${name}`);
  }
  return state.actions;
};

test.describe("the language", () => {
  test("the Language row lists the three options with the current one selected and sends the choice", async ({
    page,
  }) => {
    await showPanel(
      page,
      coreViewState(FIXTURE, [OPEN_SETTINGS], { systemLocale: "ja" }),
      NOW_MS
    );
    await page.getByRole("button", { name: /^言語:/u }).click();
    await expect(page.getByRole("menuitem")).toHaveText([
      "✓システムの設定",
      "English",
      "日本語",
    ]);
    await page.getByRole("menuitem", { name: "English" }).click();
    expect(await dispatched(page)).toEqual([
      { type: "setLanguage", language: "en" },
    ]);
  });

  test("follows the OS language when the choice is System default", async ({
    page,
  }) => {
    await showPanel(page, coreViewState(FIXTURE, [OPEN_SETTINGS], EN), NOW_MS);
    await page.getByRole("button", { name: /^Language:/u }).click();
    await expect(page.getByRole("menuitem")).toHaveText([
      "✓System default",
      "English",
      "日本語",
    ]);
  });

  test("shows English copy and sets <html lang> when the core says en", async ({
    page,
  }) => {
    await showPanel(page, coreViewState(FIXTURE, [], EN), NOW_MS);
    await expect(page.locator("html")).toHaveAttribute("lang", "en");
    await expect(page.getByRole("region", { name: "Activity" })).toBeVisible();
    await expect(
      page.getByRole("button", { name: /^Sync Now/u })
    ).toBeVisible();
    await expect(page.getByText("Unread")).toBeVisible();
  });

  test("writes the host error of a query in English", async ({ page }) => {
    await showPanel(
      page,
      coreViewState(
        FIXTURE,
        [{ type: "selectChannel", channelId: CHANNEL_MUTED }],
        EN
      ),
      NOW_MS
    );
    await expect(page.getByText("Unreachable")).toBeVisible();
    await expect(page.getByTitle(/\(ghes\.example\.test\)$/u)).toBeVisible();
  });

  test("writes a settings file notice in English, with the line prefix", async ({
    page,
  }) => {
    await showPanel(
      page,
      coreViewState(FIXTURE, dialogActions("notice-import-invalid"), EN),
      NOW_MS
    );
    const dialog = page.getByRole("dialog");
    await expect(dialog).toContainText("Couldn't Read the Settings File");
    await expect(dialog).toContainText(/Line \d+: /u);
  });

  test("names a new channel in the panel's language", async ({ page }) => {
    await showPanel(page, coreViewState(FIXTURE, [], EN), NOW_MS);
    await page.getByRole("button", { name: "Add channel" }).click();
    expect(await dispatched(page)).toEqual([
      { type: "addChannel", name: "New channel" },
    ]);
  });

  test("names a new channel in Japanese when the core says ja", async ({
    page,
  }) => {
    await showPanel(page, coreViewState(FIXTURE, []), NOW_MS);
    await page.getByRole("button", { name: "チャンネルを追加" }).click();
    expect(await dispatched(page)).toEqual([
      { type: "addChannel", name: "新しいチャンネル" },
    ]);
  });
});
