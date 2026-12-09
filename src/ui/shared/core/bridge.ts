import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

import type { Action } from "./generated/Action";
import type { ViewState } from "./generated/ViewState";
import type { ViewStateUpdate } from "./generated/ViewStateUpdate";

/** コアが状態の更新を流すイベントの名前(src-tauri/src/ipc.rs の STATE_EVENT と同じ) */
const STATE_EVENT = "state";

/** UIの操作をコアに渡す。結果はイベント経由で `subscribeViewState` に届く */
export const dispatch = async (action: Action): Promise<void> => {
  if (import.meta.env.MODE === "e2e") {
    const bridge = await import("./e2e-bridge");
    bridge.recordDispatch(action);
    return;
  }
  await invoke("dispatch", { action });
};

/** リンクをブラウザで開く。http(s)以外はシェルが拒否する */
export const openUrl = async (url: string): Promise<void> => {
  if (import.meta.env.MODE === "e2e") {
    const bridge = await import("./e2e-bridge");
    bridge.recordOpenUrl(url);
    return;
  }
  await invoke("open_url", { url });
};

/**
 * e2eのビルドだけで使う。シェルがないため、状態はテストがページへ流し込む(e2e-bridge.ts)。
 * 本番のビルドでは `import.meta.env.MODE` が定数になり、この分岐ごと取り除かれる
 */
const subscribeToE2e = (onState: (state: ViewState) => void): (() => void) => {
  let stop: (() => void) | undefined;
  let active = true;
  const start = async () => {
    try {
      const bridge = await import("./e2e-bridge");
      if (active) {
        stop = bridge.attach(onState);
      }
    } catch (error) {
      reportError(error);
    }
  };
  start();
  return () => {
    active = false;
    stop?.();
  };
};

/**
 * 初期状態（`view_state`）を読み、以降はコアの `state` イベントで更新を受け取る。
 * 初期状態の応答とイベントは、シェルが付けた同じ版番号の列に属する。
 * 複数のスレッドが並行して状態を流すため、届く順は状態の変更の順とは限らない。持っている版以前の更新は捨てる。
 * イベントの購読を先に始めるので、初期状態の応答より先にイベントが届いた場合も、新しいほうが残る。
 * 戻り値は購読を解除する関数。
 */
export const subscribeViewState = (
  onState: (state: ViewState) => void
): (() => void) => {
  if (import.meta.env.MODE === "e2e") {
    return subscribeToE2e(onState);
  }
  let active = true;
  let latestRevision = 0;
  let unlisten: (() => void) | undefined;

  const accept = (update: ViewStateUpdate) => {
    if (active && update.revision > latestRevision) {
      latestRevision = update.revision;
      onState(update.view);
    }
  };

  const start = async () => {
    try {
      const stop = await listen<ViewStateUpdate>(STATE_EVENT, (event) => {
        accept(event.payload);
      });
      // 購読の確立前に解除された場合は、確立した時点で解除する
      if (!active) {
        stop();
        return;
      }
      unlisten = stop;
      accept(await invoke<ViewStateUpdate>("view_state"));
    } catch (error) {
      reportError(error);
    }
  };
  start();

  return () => {
    active = false;
    unlisten?.();
  };
};
