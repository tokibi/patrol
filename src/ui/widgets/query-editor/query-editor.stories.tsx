import type { Meta, StoryObj } from "@storybook/react-vite";
import { fn } from "storybook/test";

import { dialogOf } from "../../shared/storybook/core-states";
import { onDialog } from "../../shared/storybook/surfaces";
import { QueryEditor } from "./query-editor";

const queryEditor = (name: string) => dialogOf(name, "queryEditor");

const meta = {
  title: "widgets/query-editor/QueryEditor",
  component: QueryEditor,
  // パネルの中のダイアログと同じ大きさ(pages/panel/dialog-host.tsx)
  decorators: [onDialog(480, 480)],
  args: { view: queryEditor("query-form"), onAction: fn() },
} satisfies Meta<typeof QueryEditor>;

export default meta;
type Story = StoryObj<typeof meta>;

/** フォームで編集する */
export const Form: Story = {};

/** 種類、関与、ラベル、リポジトリを埋めた状態 */
export const FormFilled: Story = {
  args: { view: queryEditor("query-form-filled") },
};

/** ホストが複数あるとき、取得元のホストを選べる(別のホストを指すクエリ) */
export const OtherHost: Story = { args: { view: queryEditor("query-ghes") } };

/** ホストが1つだけのとき、ホストの選択を出さない */
export const SingleHost: Story = {
  args: { view: queryEditor("query-one-host") },
};

/** フォームで表せない検索式は、検索式を直接編集する */
export const Raw: Story = { args: { view: queryEditor("query-raw") } };

/** 検索式の編集から、フォームに戻そうとした。フォームで表現できないという案内が出る */
export const RawWithHint: Story = {
  args: { view: queryEditor("query-raw-hint") },
};
