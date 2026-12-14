import { expect, test } from "@playwright/test";
import type { Page } from "@playwright/test";

import { coreViewState } from "./core-state.ts";
import { DIALOG_STATES, FIXTURE, HOST_GHES, NOW_MS } from "./dialog-states.ts";
import { dispatched, setView, showPanel } from "./panel.ts";

const stateActions = (name: string) => {
  const state = DIALOG_STATES.find((candidate) => candidate.name === name);
  if (!state) {
    throw new Error(`no state ${name}`);
  }
  return state.actions;
};

const open = async (page: Page, name: string) => {
  const state = DIALOG_STATES.find((candidate) => candidate.name === name);
  if (!state) {
    throw new Error(`no state ${name}`);
  }
  await showPanel(
    page,
    coreViewState(FIXTURE, state.actions, state.patch),
    NOW_MS
  );
  // Wait until the key receiver (registered in an effect) and the dialog's open animation (150ms) are ready
  await page.waitForTimeout(250);
};

/** The key sent to the recorder, excluding the press of the modifier key itself */
const MODIFIER_KEY = /^(?:Meta|Alt|Shift|Control)/u;

const recordedKeys = async (page: Page) => {
  const actions = await dispatched(page);
  return actions.filter(
    (action) =>
      action.type === "recordShortcutKey" && !MODIFIER_KEY.test(action.code)
  );
};

const MODIFIERS = { meta: true, shift: false, alt: true, ctrl: false };
const NONE = { meta: false, shift: false, alt: false, ctrl: false };

test.describe("the settings pane", () => {
  test("replaces the card and goes back with the button or Esc", async ({
    page,
  }) => {
    await open(page, "settings");
    await expect(page.getByText("アクティビティ")).toHaveCount(0);
    await page.getByRole("button", { name: "監視画面に戻る" }).click();
    await page.keyboard.press("Escape");
    expect(await dispatched(page)).toEqual([
      { type: "closeSettings" },
      { type: "closeSettings" },
    ]);
  });

  test("the launch at login switch follows the core and sends the toggle", async ({
    page,
  }) => {
    await open(page, "settings-launch-at-login");
    const toggle = page.getByRole("switch", { name: "ログイン時に自動起動" });
    await expect(toggle).toHaveAttribute("aria-checked", "true");
    await toggle.click();
    expect(await dispatched(page)).toEqual([
      { type: "setLaunchAtLogin", enabled: false },
    ]);
  });

  test("the window style row lists both styles and sends the choice", async ({
    page,
  }) => {
    await open(page, "settings");
    await page.getByRole("button", { name: /^表示方法:/u }).click();
    await expect(page.getByRole("menuitem")).toHaveText([
      "✓フローティング",
      "ウィンドウ",
    ]);
    await page.getByRole("menuitem", { name: "ウィンドウ" }).click();
    expect(await dispatched(page)).toEqual([
      { type: "setWindowStyle", style: "standard" },
    ]);
  });

  test("the hosts list marks the default, removes others and picks an interval", async ({
    page,
  }) => {
    await open(page, "settings");
    await expect(page.getByText("デフォルト")).toBeVisible();
    await expect(
      page.getByRole("button", { name: "github.comを削除" })
    ).toHaveCount(0);

    await page
      .getByRole("button", { name: /^ghes\.example\.testのポーリング間隔:/u })
      .click();
    await expect(page.getByRole("menuitem")).toHaveText(
      ["✓30秒".replace("✓", ""), "1分", "5分"].map((label, index) =>
        index === 1 ? `✓${label}` : label
      )
    );
    await page.getByRole("menuitem", { name: "5分" }).click();
    await page.getByRole("button", { name: "ghes.example.testを削除" }).click();

    expect(await dispatched(page)).toEqual([
      { type: "setHostPollInterval", hostId: HOST_GHES, seconds: 300 },
      { type: "removeHost", hostId: HOST_GHES },
    ]);
  });

  test("shows an interval the choices do not have, as it is", async ({
    page,
  }) => {
    await open(page, "settings-odd-interval");
    await expect(
      page.getByRole("button", {
        name: /^ghes\.example\.testのポーリング間隔: 2分/u,
      })
    ).toBeVisible();
    await expect(
      page.getByRole("button", { name: /^github\.comのポーリング間隔: 30秒/u })
    ).toBeVisible();
  });

  test("adds a host: open, type, Return", async ({ page }) => {
    await open(page, "settings");
    await page.getByRole("button", { name: "ホストを追加" }).click();
    await setView(
      page,
      coreViewState(FIXTURE, stateActions("settings-add-host"))
    );
    const field = page.getByRole("textbox", { name: "ホスト名" });
    await expect(field).toBeFocused();
    await expect(
      page.getByRole("button", { name: "追加", exact: true })
    ).toBeDisabled();

    await field.fill("ghes.corp.test");
    await setView(
      page,
      coreViewState(FIXTURE, stateActions("settings-add-host-typed"))
    );
    await expect(
      page.getByRole("button", { name: "追加", exact: true })
    ).toBeEnabled();
    await field.press("Enter");
    await page.getByRole("button", { name: "追加", exact: true }).click();

    expect(await dispatched(page)).toEqual([
      { type: "startAddingHost" },
      { type: "editNewHostname", text: "ghes.corp.test" },
      { type: "addHost" },
      { type: "addHost" },
    ]);
  });

  test("an invalid host cannot be added", async ({ page }) => {
    await open(page, "settings-add-host-invalid");
    await expect(
      page.getByRole("button", { name: "追加", exact: true })
    ).toBeDisabled();
  });

  test("Esc and the cancel button close the host field first, not the pane", async ({
    page,
  }) => {
    await open(page, "settings-add-host");
    await page.keyboard.press("Escape");
    await page.getByRole("button", { name: "キャンセル" }).click();
    expect(await dispatched(page)).toEqual([
      { type: "cancelAddingHost" },
      { type: "cancelAddingHost" },
    ]);
  });

  test("the file buttons only dispatch", async ({ page }) => {
    await open(page, "settings");
    const exportButton = page.getByRole("button", {
      name: "適用中の設定をファイルに書き出す",
      exact: true,
    });
    const importButton = page.getByRole("button", {
      name: "ファイルから読み込む",
      exact: true,
    });
    await exportButton.click();
    await importButton.click();
    expect(await dispatched(page)).toEqual([
      { type: "exportSettings" },
      { type: "importSettings" },
    ]);
  });

  test("the file buttons show their action as a tooltip", async ({ page }) => {
    await open(page, "settings");
    const exportName = "適用中の設定をファイルに書き出す";
    const importName = "ファイルから読み込む";
    await expect(
      page.getByRole("button", { name: exportName, exact: true })
    ).toHaveAttribute("title", exportName);
    await expect(
      page.getByRole("button", { name: importName, exact: true })
    ).toHaveAttribute("title", importName);
  });

  test("a dialog over the pane takes Esc, and the pane stays", async ({
    page,
  }) => {
    await open(page, "notice-read-failed");
    await page.keyboard.press("Escape");
    expect(await dispatched(page)).toEqual([{ type: "closeDialog" }]);
  });
});

const editor = (page: Page) =>
  page.getByRole("textbox", { name: "YAML", exact: true });

test.describe("the YAML editor", () => {
  test("shows the current YAML with revert and apply disabled", async ({
    page,
  }) => {
    await open(page, "settings");
    await expect(editor(page)).toHaveValue(/^# Patrol channels and queries/u);
    await expect(
      page.getByRole("button", { name: "元に戻す", exact: true })
    ).toBeDisabled();
    await expect(
      page.getByRole("button", { name: "適用", exact: true })
    ).toBeDisabled();
  });

  test("typing dispatches only edits, and Return types a line break", async ({
    page,
  }) => {
    await open(page, "settings");
    await editor(page).click();
    await page.keyboard.type("a");
    await page.keyboard.press("Enter");
    await page.keyboard.type("b");
    const actions = await dispatched(page);
    expect(actions.length).toBeGreaterThan(0);
    expect(actions.every((action) => action.type === "editSettingsYaml")).toBe(
      true
    );
    await expect(editor(page)).toHaveValue(/a\nb/u);
  });

  test("apply and revert dispatch their actions", async ({ page }) => {
    await open(page, "settings-yaml-edited");
    await expect(
      page.getByRole("button", { name: "適用", exact: true })
    ).toBeEnabled();
    await page.getByRole("button", { name: "適用", exact: true }).click();
    await page.getByRole("button", { name: "元に戻す", exact: true }).click();
    expect(await dispatched(page)).toEqual([
      { type: "applySettingsYaml" },
      { type: "revertSettingsYaml" },
    ]);
  });

  test("shows why the last apply was rejected", async ({ page }) => {
    await open(page, "settings-yaml-invalid");
    await expect(page.getByRole("alert")).toContainText(
      "version 2には対応していません"
    );
  });

  test("shows that the current settings cannot be shown as YAML", async ({
    page,
  }) => {
    await open(page, "settings-yaml-unavailable");
    await expect(page.getByRole("alert")).toContainText(
      "現在の設定をYAMLとして表示できません"
    );
    await expect(editor(page)).toHaveValue("");
  });

  test("the first Esc leaves the field and the next one closes the pane", async ({
    page,
  }) => {
    await open(page, "settings-yaml-edited");
    await editor(page).focus();
    await page.keyboard.press("Escape");
    await expect(editor(page)).not.toBeFocused();
    expect(await dispatched(page)).toEqual([]);
    await page.keyboard.press("Escape");
    expect(await dispatched(page)).toEqual([{ type: "closeSettings" }]);
  });
});

test.describe("the shortcut recorder", () => {
  test("shows the empty, the recorded and the recording states", async ({
    page,
  }) => {
    await open(page, "settings");
    await expect(
      page.getByRole("button", { name: "Patrolの表示/非表示のショートカット" })
    ).toHaveText("ショートカットを記録");
    await setView(
      page,
      coreViewState(FIXTURE, stateActions("settings-shortcut"))
    );
    await expect(
      page.getByRole("button", { name: "Patrolの表示/非表示のショートカット" })
    ).toHaveText("⌥⌘P");
    await setView(
      page,
      coreViewState(FIXTURE, stateActions("settings-recording"))
    );
    await expect(
      page.getByRole("button", { name: "Patrolの表示/非表示のショートカット" })
    ).toHaveText("キーを入力…");
  });

  test("a click starts recording and the keys go to the core as code and modifiers", async ({
    page,
  }) => {
    await open(page, "settings");
    const field = page.getByRole("button", {
      name: "Patrolの表示/非表示のショートカット",
    });
    await field.click();
    expect(await dispatched(page)).toEqual([
      { type: "startRecordingShortcut" },
    ]);

    await setView(
      page,
      coreViewState(FIXTURE, stateActions("settings-recording"))
    );
    await page.keyboard.press("Alt+Meta+KeyP");
    await page.keyboard.press("Escape");
    await page.keyboard.press("Backspace");
    await page.keyboard.press("F5");

    expect(await recordedKeys(page)).toEqual([
      { type: "recordShortcutKey", code: "KeyP", modifiers: MODIFIERS },
      { type: "recordShortcutKey", code: "Escape", modifiers: NONE },
      { type: "recordShortcutKey", code: "Backspace", modifiers: NONE },
      { type: "recordShortcutKey", code: "F5", modifiers: NONE },
    ]);
  });

  test("Esc while recording goes to the recorder, so the pane stays open", async ({
    page,
  }) => {
    await open(page, "settings");
    await page
      .getByRole("button", { name: "Patrolの表示/非表示のショートカット" })
      .click();
    await setView(
      page,
      coreViewState(FIXTURE, stateActions("settings-recording"))
    );
    await expect(page.getByText("キーを入力…")).toBeVisible();
    await page.keyboard.press("Escape");
    const actions = await dispatched(page);
    expect(actions.some((action) => action.type === "closeSettings")).toBe(
      false
    );
  });

  test("command-Q while recording is recorded as a key and does not quit", async ({
    page,
  }) => {
    await open(page, "settings");
    await page
      .getByRole("button", { name: "Patrolの表示/非表示のショートカット" })
      .click();
    await setView(
      page,
      coreViewState(FIXTURE, stateActions("settings-recording"))
    );
    await page.keyboard.press("Meta+KeyQ");
    const actions = await dispatched(page);
    expect(actions.some((action) => action.type === "quit")).toBe(false);
    expect(await recordedKeys(page)).toEqual([
      {
        type: "recordShortcutKey",
        code: "KeyQ",
        modifiers: { ...NONE, meta: true },
      },
    ]);
  });

  test("keys are not sent when the core is not recording", async ({ page }) => {
    await open(page, "settings");
    const field = page.getByRole("button", {
      name: "Patrolの表示/非表示のショートカット",
    });
    await field.focus();
    await page.keyboard.press("Alt+Meta+KeyP");
    expect(await recordedKeys(page)).toEqual([]);
  });

  test("losing the focus while recording stops it", async ({ page }) => {
    await open(page, "settings-recording");
    await page
      .getByRole("button", { name: "Patrolの表示/非表示のショートカット" })
      .focus();
    await page.getByRole("switch", { name: "ログイン時に自動起動" }).focus();
    expect(await dispatched(page)).toEqual([{ type: "stopRecordingShortcut" }]);
  });

  test("the clear button removes the shortcut without starting a recording", async ({
    page,
  }) => {
    await open(page, "settings-shortcut");
    await page.getByRole("button", { name: "ショートカットを解除" }).click();
    expect(await dispatched(page)).toEqual([
      { type: "setShortcut", shortcut: null },
    ]);
  });

  test("Tab moves the focus out instead of being recorded", async ({
    page,
  }) => {
    await open(page, "settings-recording");
    await page
      .getByRole("button", { name: "Patrolの表示/非表示のショートカット" })
      .focus();
    await page.keyboard.press("Tab");
    expect(await recordedKeys(page)).toEqual([]);
  });
});
