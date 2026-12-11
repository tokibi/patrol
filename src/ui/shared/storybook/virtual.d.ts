/** The virtual module that `.storybook/core-states.ts` builds. The states of `e2e/story-states.ts` as `ViewState` built by the real core */
declare module "virtual:patrol-view-states" {
  import type { ViewState } from "../core/generated/ViewState";

  export const states: Record<string, ViewState>;
}
