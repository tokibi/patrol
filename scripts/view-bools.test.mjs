import { describe, expect, it } from "vitest";

import { viewBoolViolations } from "./view-bools.mjs";

describe("viewBoolViolations", () => {
  it("1つの型に can の真偽値が2つあれば違反にする", () => {
    const text = `export type ActivityView = { tab: ActivityTab,
/**
 * アーカイブできるか
 */
canArchive: boolean, canUnarchive: boolean, groups: Array<ActivityDayGroup>, };`;
    expect(viewBoolViolations("ActivityView.ts", text)).toEqual([
      expect.stringContaining("canArchive、canUnarchive"),
    ]);
  });

  it("enum の別々のバリアントにあれば違反にしない", () => {
    const text = `export type ChannelDeleteView = { "type": "direct" } | { "type": "needsDestination", canBegin: boolean, } | { "type": "choosingDestination", selected: string | null, canConfirm: boolean, };`;
    expect(viewBoolViolations("ChannelDeleteView.ts", text)).toEqual([]);
  });

  it("can で始まらない真偽値とコメントの中の文字は数えない", () => {
    const text = `export type SidebarView = {
/**
 * { canFoo: boolean, canBar: boolean } はコメント
 */
canAddQuery: boolean, settingsSelected: boolean, };`;
    expect(viewBoolViolations("SidebarView.ts", text)).toEqual([]);
  });
});
