/**
 * UI の文字サイズ・角丸・影を、値ではなく役割の名前で指定させる oxlint の JS プラグイン。
 * 役割は src/ui/shared/ui/theme.css の @theme で定義する
 */

interface Node {
  value?: unknown;
}

interface Context {
  report: (descriptor: { message: string; node: Node }) => void;
}

/** Tailwind の値そのものの文字サイズ（text-xs〜text-9xl と、text-[14px] などの任意値） */
const RAW_TEXT_SIZE =
  /(?<![\w-])text-(?:xs|sm|base|lg|[2-9]?xl|\[(?:\d|clamp\(|calc\(|min\(|max\()[^\]]*\])(?![\w-])/gu;

/** Tailwind の値そのものの角丸（rounded、rounded-xl、rounded-t-lg、rounded-[10px] など） */
const RAW_RADIUS =
  /(?<![\w-])rounded(?:-(?:[trblse]|tl|tr|br|bl|ss|se|es|ee))?(?:-(?:xs|sm|md|lg|[2-4]?xl|\[[^\]]*\]|\([^)]*\)))?(?![\w-])/gu;

/** Tailwind の値そのものの影（shadow、shadow-md、shadow-[0_1px_3px_…] など） */
const RAW_SHADOW =
  /(?<![\w-])shadow(?:-(?:2xs|xs|sm|md|lg|[2-4]?xl|inner|\[[^\]]*\]|\([^)]*\)))?(?![\w-])/gu;

const ruleFor = (pattern: RegExp, messageFor: (raw: string) => string) => ({
  create: (context: Context) => {
    const check = (node: Node, text: string) => {
      for (const match of text.matchAll(pattern)) {
        context.report({ message: messageFor(match[0]), node });
      }
    };
    return {
      Literal: (node: Node) => {
        if (typeof node.value === "string") {
          check(node, node.value);
        }
      },
      TemplateElement: (node: Node & { value: { raw: string } }) =>
        check(node, node.value.raw),
    };
  },
});

const ROLES = "役割は src/ui/shared/ui/theme.css の @theme にある";

export default {
  meta: { name: "design-token" },
  rules: {
    "no-raw-radius": ruleFor(
      RAW_RADIUS,
      (raw) =>
        `角丸 ${raw} を値で指定しない。役割の名前（rounded-nested・rounded-control・rounded-row・rounded-surface・rounded-panel）か、rounded-full・rounded-none で指定する。${ROLES}`
    ),
    "no-raw-shadow": ruleFor(
      RAW_SHADOW,
      (raw) =>
        `影 ${raw} を値で指定しない。役割の名前（shadow-surface・shadow-overlay）か shadow-none で指定する。輪郭は ring-* を使う。${ROLES}`
    ),
    "no-raw-text-size": ruleFor(
      RAW_TEXT_SIZE,
      (raw) =>
        `文字サイズ ${raw} を値で指定しない。役割の名前（text-title・text-body・text-meta）で指定する。${ROLES}`
    ),
  },
};
