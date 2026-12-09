import type { Meta, StoryObj } from "@storybook/react-vite";
import { fn } from "storybook/test";

import { settingsOf } from "../../shared/storybook/core-states";
import { onCard } from "../../shared/storybook/surfaces";
import { SettingsPane } from "./settings-pane";

const meta = {
  title: "widgets/settings/SettingsPane",
  component: SettingsPane,
  decorators: [onCard(600)],
  parameters: { layout: "fullscreen" },
  args: { view: settingsOf("settings"), onAction: fn() },
} satisfies Meta<typeof SettingsPane>;

export default meta;
type Story = StoryObj<typeof meta>;

export const Default: Story = {};

export const LaunchAtLogin: Story = {
  args: { view: settingsOf("settings-launch-at-login") },
};

export const ShortcutSet: Story = {
  args: { view: settingsOf("settings-shortcut") },
};

/** ショートカットのキーを待っている */
export const RecordingShortcut: Story = {
  args: { view: settingsOf("settings-recording") },
};

export const AddingHost: Story = {
  args: { view: settingsOf("settings-add-host") },
};

export const AddingHostTyped: Story = {
  args: { view: settingsOf("settings-add-host-typed") },
};

export const AddingHostInvalid: Story = {
  args: { view: settingsOf("settings-add-host-invalid") },
};

/** 選択肢にない間隔(設定ファイルから来た値)は、その値のまま出す */
export const OddPollInterval: Story = {
  args: { view: settingsOf("settings-odd-interval") },
};
