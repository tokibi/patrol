import type { Meta, StoryObj } from "@storybook/react-vite";
import { fn } from "storybook/test";

import { onDialog } from "../storybook/surfaces";
import { FormBody, FormFooter, FormHeader, FormRow, FormSection } from "./form";
import { Switch } from "./switch";

const meta = {
  title: "shared/ui/Form",
  component: FormBody,
  decorators: [onDialog(480)],
  // どのストーリーも、`render` で中身を組む
  args: { children: null },
} satisfies Meta<typeof FormBody>;

export default meta;
type Story = StoryObj<typeof meta>;

/** カードに、ラベルとコントロールの行が並ぶ。行の間は区切り線 */
export const Rows: Story = {
  render: () => (
    <FormBody>
      <FormSection>
        <FormRow label="通知を受け取る">
          <span className="min-w-0 flex-1" />
          <Switch checked label="通知を受け取る" onChange={fn()} />
        </FormRow>
        <FormRow label="メニューバーに表示">
          <span className="min-w-0 flex-1" />
          <Switch checked={false} label="メニューバーに表示" onChange={fn()} />
        </FormRow>
      </FormSection>
    </FormBody>
  ),
};

/** 見出しの右端にリンクなどを置ける。脚注は10ptの説明文 */
export const HeaderAndFooter: Story = {
  render: () => (
    <FormBody>
      <FormSection
        footer={<FormFooter>変更はすぐに保存されます。</FormFooter>}
        header={
          <FormHeader title="通知">
            <span className="text-ink-secondary">すべて選択</span>
          </FormHeader>
        }
      >
        <FormRow label="新しい検索結果">
          <span className="min-w-0 flex-1" />
          <Switch checked label="新しい検索結果" onChange={fn()} />
        </FormRow>
      </FormSection>
    </FormBody>
  ),
};

/** 親のラベルの下の設定行は、字下げして控えめな色にする */
export const IndentedRow: Story = {
  render: () => (
    <FormBody>
      <FormSection>
        <FormRow label="通知">
          <span className="min-w-0 flex-1" />
          <Switch checked label="通知" onChange={fn()} />
        </FormRow>
        <FormRow indent label="CIの変化">
          <span className="min-w-0 flex-1" />
          <Switch checked label="CIの変化" onChange={fn()} />
        </FormRow>
      </FormSection>
    </FormBody>
  ),
};

/** 内容が上端に揃う行(アイコンのパレット) */
export const TopAlignedRow: Story = {
  render: () => (
    <FormBody>
      <FormSection>
        <FormRow label="アイコン" top>
          <span className="text-ink-secondary">
            内容は上端に揃い、ラベルとの間は20pxあく。
          </span>
        </FormRow>
      </FormSection>
    </FormBody>
  ),
};

/** カードを縦に並べると、20pxあく */
export const TwoSections: Story = {
  render: () => (
    <FormBody>
      <FormSection header={<FormHeader title="1枚目" />}>
        <FormRow label="行">{null}</FormRow>
      </FormSection>
      <FormSection emptyFooter header={<FormHeader title="2枚目" />}>
        <FormRow label="行">{null}</FormRow>
      </FormSection>
    </FormBody>
  ),
};
