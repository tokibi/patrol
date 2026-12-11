import path from "node:path";

import type { Plugin } from "vite";

const BRIDGE = path.join(
  import.meta.dirname,
  "..",
  "src/ui/shared/core/bridge.ts"
);
const MOCK_BRIDGE = path.join(import.meta.dirname, "mock-bridge.ts");

/** Replaces bridge.ts of `shared/core` (which calls Tauri's `invoke`) with a mock that only records actions */
export const mockBridge = (): Plugin => ({
  name: "patrol-mock-bridge",
  enforce: "pre",
  async resolveId(source, importer, options) {
    if (!source.endsWith("/bridge")) {
      return;
    }
    const resolved = await this.resolve(source, importer, {
      ...options,
      skipSelf: true,
    });
    return resolved?.id === BRIDGE ? MOCK_BRIDGE : undefined;
  },
});
