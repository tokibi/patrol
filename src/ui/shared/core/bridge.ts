import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWebviewWindow } from "@tauri-apps/api/webviewWindow";

import type { Action } from "./generated/Action";
import type { ViewState } from "./generated/ViewState";
import type { ViewStateUpdate } from "./generated/ViewStateUpdate";

/** The name of the event the core uses to send state updates (same as STATE_EVENT in src-tauri/src/ipc.rs) */
const STATE_EVENT = "state";

/** Passes UI actions to the core. The result reaches `subscribeViewState` through an event */
export const dispatch = async (action: Action): Promise<void> => {
  if (import.meta.env.MODE === "e2e") {
    const bridge = await import("./e2e-bridge");
    bridge.recordDispatch(action);
    return;
  }
  await invoke("dispatch", { action });
};

/** Opens a link in the browser. The shell rejects anything other than http(s) */
export const openUrl = async (url: string): Promise<void> => {
  if (import.meta.env.MODE === "e2e") {
    const bridge = await import("./e2e-bridge");
    bridge.recordOpenUrl(url);
    return;
  }
  await invoke("open_url", { url });
};

/**
 * Used only in the e2e build. There is no shell, so the test feeds state into the page (e2e-bridge.ts).
 * In the production build `import.meta.env.MODE` is a constant, and this whole branch is removed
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
 * Reads the initial state (`view_state`), then receives updates through the core's `state` event.
 * The initial-state response and the events belong to the same series of version numbers that the shell assigns.
 * Several threads send state concurrently, so the arrival order does not always match the order of the state changes. Updates at or below the version we hold are dropped.
 * The event subscription starts first, so even if an event arrives before the initial-state response, the newer one wins.
 * The return value is a function that cancels the subscription.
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
      // A listener without a target receives every event, even one the shell sent to the other window's label.
      // Naming this window's label makes the shell's `emit_to` reach only the surface that is shown
      const stop = await listen<ViewStateUpdate>(
        STATE_EVENT,
        (event) => {
          accept(event.payload);
        },
        { target: getCurrentWebviewWindow().label }
      );
      // If it is cancelled before the subscription is established, it is cancelled as soon as it is established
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
