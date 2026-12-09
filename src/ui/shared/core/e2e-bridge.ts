/**
 * e2eのビルド(`vite --mode e2e`)だけに入る、シェルの代わり。本番のビルドには含まれない(bridge.ts)。
 * Playwrightが、実際のコアが作った `ViewState` を `setViewState` で流し込み、UIが渡した操作を `dispatched` から読む。
 */
import type { Action } from "./generated/Action";
import type { ViewState } from "./generated/ViewState";

interface PatrolE2e {
  /** UIから渡された操作。呼び出された順 */
  dispatched: Action[];
  /** UIが開こうとしたURL。呼び出された順 */
  opened: string[];
  /** UIが描く状態を差し替える */
  setViewState: (state: ViewState) => void;
}

declare global {
  interface Window {
    __patrolE2e?: PatrolE2e;
  }
}

const dispatched: Action[] = [];
const opened: string[] = [];

export const recordDispatch = (action: Action) => {
  dispatched.push(action);
};

export const recordOpenUrl = (url: string) => {
  opened.push(url);
};

/** `window.__patrolE2e` を公開して、状態の受け取りを始める。戻り値は解除する関数 */
export const attach = (onState: (state: ViewState) => void): (() => void) => {
  window.__patrolE2e = { dispatched, opened, setViewState: onState };
  return () => {
    window.__patrolE2e = undefined;
  };
};
