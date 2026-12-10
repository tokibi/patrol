import type { Meta, StoryObj } from "@storybook/react-vite";
import { fn } from "storybook/test";

import { dialogOf } from "../../shared/storybook/core-states";
import { onDialog } from "../../shared/storybook/surfaces";
import { Notice } from "./notice";

const notice = (name: string) => dialogOf(name, "notice").notice;

const meta = {
  title: "widgets/alerts/Notice",
  component: Notice,
  decorators: [onDialog(380)],
  args: { view: notice("notice-import-invalid"), onAction: fn() },
} satisfies Meta<typeof Notice>;

export default meta;
type Story = StoryObj<typeof meta>;

/** 設定ファイルの中身が正しくない。行番号つきの理由が続く */
export const ImportInvalid: Story = {};

export const FileReadFailed: Story = {
  args: { view: notice("notice-read-failed") },
};

export const FileWriteFailed: Story = {
  args: { view: notice("notice-write-failed") },
};

export const ExportFailed: Story = {
  args: { view: notice("notice-export-failed") },
};
