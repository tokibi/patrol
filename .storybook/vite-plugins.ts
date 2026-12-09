import path from "node:path";

import type { Plugin } from "vite";

const BRIDGE = path.join(
  import.meta.dirname,
  "..",
  "src/ui/shared/core/bridge.ts"
);
const MOCK_BRIDGE = path.join(import.meta.dirname, "mock-bridge.ts");

/** `shared/core` のbridge.ts(Tauriの `invoke` を呼ぶ)を、操作を記録するだけのモックに差し替える */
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
