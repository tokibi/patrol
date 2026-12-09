// use-now.ts より先に、現在時刻を固定する
import "./fixed-clock.ts";
import "../src/ui/app/app.css";
import "./preview.css";
import type { Preview } from "@storybook/react-vite";

import { setMockViewState } from "./mock-bridge.ts";
import { applyTheme } from "./theme.ts";
import type { Theme } from "./theme.ts";

const preview: Preview = {
  parameters: {
    layout: "padded",
    controls: { expanded: true },
  },
  globalTypes: {
    theme: {
      description: "ライト / ダーク",
      toolbar: {
        title: "テーマ",
        icon: "circlehollow",
        items: [
          { value: "system", title: "OSの設定", icon: "browser" },
          { value: "light", title: "ライト", icon: "sun" },
          { value: "dark", title: "ダーク", icon: "moon" },
        ],
        dynamicTitle: true,
      },
    },
  },
  initialGlobals: { theme: "light" },
  decorators: [
    (Story, context) => {
      applyTheme(context.globals.theme as Theme);
      // `PanelPage` が、モックのシェルから受け取る状態
      setMockViewState(context.parameters.viewState);
      return Story();
    },
  ],
};

export default preview;
