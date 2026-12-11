import type { Page } from "@playwright/test";

import type { Action } from "../src/ui/shared/core/generated/Action.ts";
import type { ViewState } from "../src/ui/shared/core/generated/ViewState.ts";

/** The fixed screen height (px). The width is `layout.panelWidth`, which the core exposes */
const PANEL_HEIGHT = 600;

/**
 * Opens the panel and renders `view`. The window width matches `layout.panelWidth`, as in the shell.
 * `nowMs` is the "now" of relative times (pinned with Playwright's clock)
 */
export const showPanel = async (page: Page, view: ViewState, nowMs: number) => {
  await page.clock.install({ time: nowMs });
  await page.setViewportSize({
    width: Math.ceil(view.layout.panelWidth),
    height: PANEL_HEIGHT,
  });
  await page.goto("/");
  await page.waitForFunction(() => window.__patrolE2e !== undefined);
  await setView(page, view);
};

/** Treats the core state as updated (corresponds to the shell's `state` event) */
export const setView = async (page: Page, view: ViewState) => {
  await page.evaluate((state) => window.__patrolE2e?.setViewState(state), view);
};

/** The actions the UI passed to the core, in the order they were called */
export const dispatched = (page: Page): Promise<Action[]> =>
  page.evaluate(() => window.__patrolE2e?.dispatched ?? []);

/** The URLs the UI tried to open, in the order they were called */
export const openedUrls = (page: Page): Promise<string[]> =>
  page.evaluate(() => window.__patrolE2e?.opened ?? []);
