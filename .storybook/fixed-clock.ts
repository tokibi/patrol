/**
 * Pins the current time to the "now" of the demo fixture, so relative times ("3 時間前") look the same whenever you open Storybook.
 * `use-now.ts` reads `Date.now()` at load time, so `preview.ts` imports this file first
 */
import { NOW_MS } from "../e2e/story-states.ts";

Date.now = () => NOW_MS;
