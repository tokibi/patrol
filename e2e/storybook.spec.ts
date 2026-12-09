/**
 * Storybook の、すべてのストーリーが、コンソールにエラーを出さずに描画できることの確認。
 * 開発サーバー(playwright.config.ts が起動する)の、プレビューのiframeを1つ開き、
 * Storybookのチャンネルでストーリーを切り替えて、描画の終わりを待つ。ストーリーごとにページを開くより速い
 */
import { expect, test } from "@playwright/test";
import type { Page } from "@playwright/test";

const STORYBOOK = "http://127.0.0.1:6007";

interface IndexEntry {
  id: string;
  type: string;
}

/**
 * アプリの外の、ブラウザの既知の通知。`applyPushOut` がサイズ監視の中でレイアウトを変えるため、
 * Safariが出す。描画には影響せず、アプリでも出る
 */
const BENIGN = ["ResizeObserver loop completed with undelivered notifications"];

/** ストーリーを切り替え、描画が終わったら、その結果(`success` か `error`)を返す */
const renderStory = (page: Page, storyId: string): Promise<string> =>
  page.evaluate(
    (id) =>
      // oxlint-disable-next-line promise/avoid-new -- チャンネルのイベントを、1度だけ結果にするため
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

/** 描画された画像(SFシンボルなど)の読み込みが終わるまで待つ。失敗は、コンソールのエラーになる */
const imagesLoaded = (page: Page) =>
  page.evaluate(() =>
    Promise.all(
      [...document.images].map((image) =>
        image.complete
          ? Promise.resolve()
          : // oxlint-disable-next-line promise/avoid-new -- 画像のloadとerrorのイベントを待つため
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
  // 最初のストーリーで、コアのexampleのビルドとSFシンボルの描画が走る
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

  // 1つのiframeで、1つずつ描画する(同時に切り替えられない)
  for (const id of ids) {
    current = id;
    // oxlint-disable-next-line no-await-in-loop -- ストーリーの切り替えは、描画の終わりを待ってから
    const result = await renderStory(page, id);
    if (result !== "success") {
      problems.push(`${id}: the story did not render (${result})`);
    }
    // oxlint-disable-next-line no-await-in-loop -- 同じ
    await imagesLoaded(page);
  }

  expect(problems).toEqual([]);
});
