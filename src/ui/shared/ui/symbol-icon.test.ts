import { describe, expect, it } from "vitest";

import { symbolUrl } from "./symbol-icon";

describe("symbolUrl", () => {
  it("builds the patrol-symbol URL with the defaults", () => {
    expect(symbolUrl("tray.full")).toBe(
      "patrol-symbol://localhost/tray.full?size=13&weight=regular&scale=2"
    );
  });

  it("passes size, weight and scale through", () => {
    expect(symbolUrl("eye", { size: 18, weight: "medium", scale: 3 })).toBe(
      "patrol-symbol://localhost/eye?size=18&weight=medium&scale=3"
    );
  });
});
