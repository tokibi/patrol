import { action } from "storybook/actions";
/**
 * ストーリーでの、シェルとの通信(`src/ui/shared/core/bridge.ts`)の代わり。
 * 操作とURLはActionsパネルに記録するだけで、コアは動かない。
 * `useViewState` を使うページ(`PanelPage`)には、ストーリーのパラメータ `viewState`(状態の名前)の状態を、最初の状態として渡す。
 * `vite-plugins.ts` が、bridge.ts をこのファイルに差し替える
 */
import { states } from "virtual:patrol-view-states";

import type { Action } from "../src/ui/shared/core/generated/Action";
import type { ViewState } from "../src/ui/shared/core/generated/ViewState";

const logDispatch = action("dispatch");
const logOpenUrl = action("openUrl");

/** 次に `subscribeViewState` が受け取る状態の名前。プレビューの装飾が、ストーリーごとに決める */
let current: string | undefined;

export const setMockViewState = (name: string | undefined) => {
  current = name;
};

export const dispatch = (value: Action): Promise<void> => {
  logDispatch(value);
  return Promise.resolve();
};

export const openUrl = (url: string): Promise<void> => {
  logOpenUrl(url);
  return Promise.resolve();
};

/** 購読を解除する関数。モックには、解除するものがない */
const stopSubscription = (): void => {
  // 何もしない
};

export const subscribeViewState = (
  onState: (state: ViewState) => void
): (() => void) => {
  const state = current === undefined ? undefined : states[current];
  if (state) {
    onState(state);
  }
  return stopSubscription;
};
