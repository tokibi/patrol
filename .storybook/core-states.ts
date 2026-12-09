/**
 * 仮想モジュール `virtual:patrol-view-states`。ウィジェットのストーリーに、実際のコアが作った `ViewState` を渡す。
 * 状態の一覧は `e2e/story-states.ts`。ストーリーの読み込みのたびに、コアのexampleでその全部を作り直すため、
 * コードとストーリーのデータはずれない(コアを変えたら、Storybookを再起動する)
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
