/**
 * Checks that every Storybook story renders without console errors.
 * Opens one preview iframe of the dev server (started by playwright.config.ts),
 * switches stories over Storybook's channel, and waits for rendering to finish. This is faster than opening a page per story
 */
import { expect, test } from "@playwright/test";
import type { Page } from "@playwright/test";

const STORYBOOK = "http://127.0.0.1:6007";

interface IndexEntry {
  id: string;
  type: string;
}

/**
 * A known browser notice from outside the app. Safari emits it because `applyPushOut` changes the layout inside a size observer.
 * It does not affect rendering, and it appears in the app too
 */
const BENIGN = ["ResizeObserver loop completed with undelivered notifications"];

/** Switches the story and, when rendering finishes, returns the result (`success` or `error`) */
const renderStory = (page: Page, storyId: string): Promise<string> =>
  page.evaluate(
    (id) =>
      // oxlint-disable-next-line promise/avoid-new -- to turn a channel event into a result exactly once
      new Promise<string>((resolve) => {
        const channel = (
          window as unknown as {
            __STORYBOOK_ADDONS_CHANNEL__: {
              on: (event: string, handler: (payload: never) => void) => void;
              off: (event: string, handler: (payload: never) => void) => void;
              emit: (event: string, payload: unknown) => void;
            };
          }
        ).__STORYBOOK_ADDONS_CHANNEL__;
        const failures = [
          "storyErrored",
          "storyThrewException",
          "storyMissing",
          "playFunctionThrewException",
        ];
        const stop: (() => void)[] = [];
        const finish = (result: string) => {
          for (const fn of stop) {
            fn();
          }
          resolve(result);
        };
        const listen = (event: string, handler: (payload: never) => void) => {
          channel.on(event, handler);
          stop.push(() => channel.off(event, handler));
        };
        listen("storyFinished", ((payload: {
          storyId: string;
          status: string;
        }) => {
          if (payload.storyId === id) {
            finish(payload.status);
          }
        }) as (payload: never) => void);
        for (const event of failures) {
          listen(event, () => finish("error"));
        }
        channel.emit("setCurrentStory", { storyId: id, viewMode: "story" });
      }),
    storyId
  );

/** Waits until the rendered images (SF symbols and so on) finish loading. A failure becomes a console error */
const imagesLoaded = (page: Page) =>
  page.evaluate(() =>
    Promise.all(
      [...document.images].map((image) =>
        image.complete
          ? Promise.resolve()
          : // oxlint-disable-next-line promise/avoid-new -- to wait for the image load and error events
            new Promise((resolve) => {
              image.addEventListener("load", resolve);
              image.addEventListener("error", resolve);
            })
      )
    )
  );

test("every story renders without a console error", async ({
  page,
  request,
}) => {
  // The first story triggers the build of the core example and the rendering of the SF symbols
  test.setTimeout(300_000);

  const response = await request.get(`${STORYBOOK}/index.json`);
  const index = (await response.json()) as {
    entries: Record<string, IndexEntry>;
  };
  const ids = Object.values(index.entries)
    .filter((entry) => entry.type === "story")
    .map((entry) => entry.id);
  expect(ids.length).toBeGreaterThan(0);

  const problems: string[] = [];
  let current = "(loading)";
  const report = (message: string) => {
    if (!BENIGN.some((known) => message.includes(known))) {
      problems.push(`${current}: ${message}`);
    }
  };
  page.on("console", (message) => {
    if (message.type() === "error") {
      report(message.text());
    }
  });
  page.on("pageerror", (error) => report(String(error)));

  await page.goto(`${STORYBOOK}/iframe.html?viewMode=story&id=${ids[0]}`);
  await page.waitForFunction(
    () =>
      "__STORYBOOK_ADDONS_CHANNEL__" in window &&
      document.querySelector("#storybook-root")?.childElementCount !== 0
  );

  // Renders one at a time in one iframe (stories cannot be switched concurrently)
  for (const id of ids) {
    current = id;
    // oxlint-disable-next-line no-await-in-loop -- switch stories only after the previous render finishes
    const result = await renderStory(page, id);
    if (result !== "success") {
      problems.push(`${id}: the story did not render (${result})`);
    }
    // oxlint-disable-next-line no-await-in-loop -- same
    await imagesLoaded(page);
  }

  expect(problems).toEqual([]);
});
