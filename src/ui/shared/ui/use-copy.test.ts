import { afterEach, describe, expect, it, vi } from "vitest";

import { writeToClipboard } from "./use-copy";

const stubClipboard = (clipboard: unknown) =>
  vi.stubGlobal("navigator", { clipboard });

describe("writeToClipboard", () => {
  afterEach(() => {
    vi.unstubAllGlobals();
  });

  it("is true, and writes the text, once the clipboard accepts it", async () => {
    const writeText = vi.fn().mockResolvedValue(undefined);
    stubClipboard({ writeText });
    expect(await writeToClipboard("is:open is:pr")).toBe(true);
    expect(writeText).toHaveBeenCalledWith("is:open is:pr");
  });

  it("is false when the clipboard rejects the write", async () => {
    stubClipboard({
      writeText: vi.fn().mockRejectedValue(new Error("denied")),
    });
    expect(await writeToClipboard("x")).toBe(false);
  });

  it("is false when there is no clipboard", async () => {
    stubClipboard(undefined);
    expect(await writeToClipboard("x")).toBe(false);
  });
});
