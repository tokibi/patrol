/**
 * Virtual module `virtual:patrol-view-states`. Gives the widget stories a `ViewState` that the real core built.
 * The list of states is `e2e/story-states.ts`. Every time the stories load, the core example rebuilds all of them,
 * so the code and the story data cannot drift apart (restart Storybook after you change the core)
 */
import type { Plugin } from "vite";

import { coreViewState } from "../e2e/core-state.ts";
import { FIXTURE, STORY_STATES } from "../e2e/story-states.ts";

const ID = "virtual:patrol-view-states";
const RESOLVED = `\0${ID}`;

export const coreStates = (): Plugin => ({
  name: "patrol-core-states",
  resolveId(source) {
    return source === ID ? RESOLVED : undefined;
  },
  load(id) {
    if (id !== RESOLVED) {
      return;
    }
    const states = Object.fromEntries(
      STORY_STATES.map(({ name, actions, patch }) => [
        name,
        coreViewState(FIXTURE, actions, patch),
      ])
    );
    return `export const states = ${JSON.stringify(states)};`;
  },
});
