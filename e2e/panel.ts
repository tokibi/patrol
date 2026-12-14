import type { Page } from "@playwright/test";

import type { Action } from "../src/ui/shared/core/generated/Action.ts";
import type { ViewState } from "../src/ui/shared/core/generated/ViewState.ts";

const PANEL_HEIGHT = 600;

export const frameWidth = (view: ViewState): number =>
  Math.ceil(
    view.layout.frame.type === "floating"
      ? view.layout.frame.panelWidth
      : view.layout.frame.minWidth
  );

/**
 * `nowMs` is the "now" of relative times (pinned with Playwright's clock)
 */
export const showPanel = async (page: Page, view: ViewState, nowMs: number) => {
  await page.clock.install({ time: nowMs });
  await page.setViewportSize({
    width: frameWidth(view),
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
