import { action } from "storybook/actions";
/**
 * Stands in for the communication with the shell (`src/ui/shared/core/bridge.ts`) in stories.
 * It only records actions and URLs in the Actions panel; the core does not run.
 * For pages that use `useViewState` (`PanelPage`), it passes the state named by the story parameter `viewState` as the initial state.
 * `vite-plugins.ts` swaps bridge.ts for this file
 */
import { states } from "virtual:patrol-view-states";

import type { Action } from "../src/ui/shared/core/generated/Action";
import type { ViewState } from "../src/ui/shared/core/generated/ViewState";

const logDispatch = action("dispatch");
const logOpenUrl = action("openUrl");

/** The state name that `subscribeViewState` receives next. The preview decorator sets it for each story */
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

/** A function that cancels the subscription. The mock has nothing to cancel */
const stopSubscription = (): void => {
  // Does nothing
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
