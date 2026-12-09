/** `.storybook/core-states.ts` が作る仮想モジュール。`e2e/story-states.ts` の状態を、実際のコアで作った `ViewState` */
declare module "virtual:patrol-view-states" {
  import type { ViewState } from "../core/generated/ViewState";

  export const states: Record<string, ViewState>;
}
