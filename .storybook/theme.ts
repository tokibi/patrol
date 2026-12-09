/**
 * ツールバーのライト/ダークの切り替え。アプリのテーマは `prefers-color-scheme` のメディアクエリで切り替わる(theme.css)ため、
 * OSの設定を変えずに切り替えるには、そのメディアクエリの条件を書き換える。
 * 条件を `all` にするとダークの規則が常に効き、`not all` にすると常に効かない。`system` は、書き換えを元に戻す
 */
export type Theme = "system" | "light" | "dark";

const DARK_QUERY = "prefers-color-scheme";

/** 書き換える前の条件 */
const original = new WeakMap<CSSMediaRule, string>();

const mediaRules = (rules: CSSRuleList): CSSMediaRule[] => {
  const found: CSSMediaRule[] = [];
  for (const rule of rules) {
    if (rule instanceof CSSMediaRule) {
      found.push(rule);
    }
    // ネストした規則(`@layer` の中の `@media` など)も探す
    if ("cssRules" in rule) {
      found.push(...mediaRules((rule as CSSGroupingRule).cssRules));
    }
  }
  return found;
};

const darkRules = (): CSSMediaRule[] => {
  const found: CSSMediaRule[] = [];
  for (const sheet of document.styleSheets) {
    try {
      found.push(...mediaRules(sheet.cssRules));
    } catch {
      // 別のオリジンのスタイルシートは読めない。アプリのCSSではない
    }
  }
  return found.filter(
    (rule) => original.has(rule) || rule.media.mediaText.includes(DARK_QUERY)
  );
};

/** ダークの規則の、新しい条件。`base` は、書き換える前の条件 */
const conditionFor = (theme: Theme, base: string) => {
  if (theme === "system") {
    return base;
  }
  return theme === "dark" ? "all" : "not all";
};

export const applyTheme = (theme: Theme) => {
  for (const rule of darkRules()) {
    const base = original.get(rule) ?? rule.media.mediaText;
    original.set(rule, base);
    rule.media.mediaText = conditionFor(theme, base);
  }
  document.documentElement.style.colorScheme =
    theme === "system" ? "light dark" : theme;
};
