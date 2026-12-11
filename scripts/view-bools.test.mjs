import { describe, expect, it } from "vitest";

import { viewBoolViolations } from "./view-bools.mjs";

describe("viewBoolViolations", () => {
  it("reports a violation for two can booleans in one type", () => {
    const text = `export type ActivityView = { tab: ActivityTab,
/**
 * Whether it can be archived
 */
canArchive: boolean, canUnarchive: boolean, groups: Array<ActivityDayGroup>, };`;
    expect(viewBoolViolations("ActivityView.ts", text)).toEqual([
      expect.stringContaining("canArchive, canUnarchive"),
    ]);
  });

  it("does not report can booleans in separate enum variants", () => {
    const text = `export type ChannelDeleteView = { "type": "direct" } | { "type": "needsDestination", canBegin: boolean, } | { "type": "choosingDestination", selected: string | null, canConfirm: boolean, };`;
    expect(viewBoolViolations("ChannelDeleteView.ts", text)).toEqual([]);
  });

  it("does not count booleans that do not start with can or text inside comments", () => {
    const text = `export type SidebarView = {
/**
 * { canFoo: boolean, canBar: boolean } is a comment
 */
canAddQuery: boolean, settingsSelected: boolean, };`;
    expect(viewBoolViolations("SidebarView.ts", text)).toEqual([]);
  });
});
