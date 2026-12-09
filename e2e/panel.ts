import type { Page } from "@playwright/test";

import type { Action } from "../src/ui/shared/core/generated/Action.ts";
import type { ViewState } from "../src/ui/shared/core/generated/ViewState.ts";

/** 画面の固定の高さ(px)。幅は、コアが公開する `layout.panelWidth` */
const PANEL_HEIGHT = 600;

/**
 * パネルを開き、`view` を描かせる。ウィンドウの幅は、シェルと同じく `layout.panelWidth` に合わせる。
 * `nowMs` は、相対時間の「いま」(Playwrightの時計で固定する)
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

/** コアの状態が更新されたことにする(シェルの `state` イベントに当たる) */
export const setView = async (page: Page, view: ViewState) => {
  await page.evaluate((state) => window.__patrolE2e?.setViewState(state), view);
};

/** UIがコアに渡した操作。呼び出された順 */
export const dispatched = (page: Page): Promise<Action[]> =>
  page.evaluate(() => window.__patrolE2e?.dispatched ?? []);

/** UIが開こうとしたURL。呼び出された順 */
export const openedUrls = (page: Page): Promise<string[]> =>
  page.evaluate(() => window.__patrolE2e?.opened ?? []);
