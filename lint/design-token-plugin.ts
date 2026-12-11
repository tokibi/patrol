/**
 * An oxlint JS plugin that makes UI font sizes, border radii and shadows go by role name instead of by value.
 * Roles are defined in the @theme of src/ui/shared/ui/theme.css
 */

interface Node {
  value?: unknown;
}

interface Context {
  report: (descriptor: { message: string; node: Node }) => void;
}

/** Raw Tailwind font sizes (text-xs to text-9xl, and arbitrary values such as text-[14px]) */
const RAW_TEXT_SIZE =
  /(?<![\w-])text-(?:xs|sm|base|lg|[2-9]?xl|\[(?:\d|clamp\(|calc\(|min\(|max\()[^\]]*\])(?![\w-])/gu;

/** Raw Tailwind border radii (rounded, rounded-xl, rounded-t-lg, rounded-[10px] and so on) */
const RAW_RADIUS =
  /(?<![\w-])rounded(?:-(?:[trblse]|tl|tr|br|bl|ss|se|es|ee))?(?:-(?:xs|sm|md|lg|[2-4]?xl|\[[^\]]*\]|\([^)]*\)))?(?![\w-])/gu;

/** Raw Tailwind shadows (shadow, shadow-md, shadow-[0_1px_3px_…] and so on) */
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

/** The list of roles is not copied into the message, so it cannot go stale. The message points to where they are defined */
const where = (prefix: string, example: string) =>
  `役割は src/ui/shared/ui/theme.css の ${prefix}-* の定義にある(例: ${example})`;

export default {
  meta: { name: "design-token" },
  rules: {
    "no-raw-radius": ruleFor(
      RAW_RADIUS,
      (raw) =>
        `角丸 ${raw} を値で指定しない。役割の名前で指定する(rounded-full と rounded-none は使える)。${where("--radius", "rounded-control")}`
    ),
    "no-raw-shadow": ruleFor(
      RAW_SHADOW,
      (raw) =>
        `影 ${raw} を値で指定しない。役割の名前か shadow-none で指定する。輪郭は ring-* を使う。${where("--shadow", "shadow-surface")}`
    ),
    "no-raw-text-size": ruleFor(
      RAW_TEXT_SIZE,
      (raw) =>
        `文字サイズ ${raw} を値で指定しない。役割の名前で指定する。${where("--text", "text-body")}`
    ),
  },
};
