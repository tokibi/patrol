// Pins the current time before use-now.ts loads
import "./fixed-clock.ts";
import "../src/ui/app/app.css";
import "./preview.css";
import type { Preview } from "@storybook/react-vite";

import { LocaleProvider } from "../src/ui/shared/i18n/index.ts";
import type { Locale } from "../src/ui/shared/i18n/index.ts";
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
    locale: {
      description: "表示言語",
      toolbar: {
        title: "言語",
        icon: "globe",
        items: [
          { value: "ja", title: "日本語" },
          { value: "en", title: "English" },
        ],
        dynamicTitle: true,
      },
    },
  },
  initialGlobals: { theme: "light", locale: "ja" },
  decorators: [
    (Story, context) => {
      applyTheme(context.globals.theme as Theme);
      // The state that `PanelPage` receives from the mock shell
      setMockViewState(context.parameters.viewState);
      return (
        <LocaleProvider locale={context.globals.locale as Locale}>
          <Story />
        </LocaleProvider>
      );
    },
  ],
};

export default preview;
