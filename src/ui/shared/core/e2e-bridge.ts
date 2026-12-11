/**
 * Stands in for the shell, and exists only in the e2e build (`vite --mode e2e`). The production build does not include it (bridge.ts).
 * Playwright feeds a `ViewState` built by the real core through `setViewState`, and reads the actions the UI passed from `dispatched`
 */
import type { Action } from "./generated/Action";
import type { ViewState } from "./generated/ViewState";

interface PatrolE2e {
  /** The actions passed by the UI, in the order they were called */
  dispatched: Action[];
  /** The URLs the UI tried to open, in the order they were called */
  opened: string[];
  /** Replaces the state the UI draws */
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

/** Exposes `window.__patrolE2e` and starts receiving state. The return value is a function that cancels it */
export const attach = (onState: (state: ViewState) => void): (() => void) => {
  window.__patrolE2e = { dispatched, opened, setViewState: onState };
  return () => {
    window.__patrolE2e = undefined;
  };
};
