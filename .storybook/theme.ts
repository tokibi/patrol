/**
 * Toolbar light/dark switch. The app theme follows the `prefers-color-scheme` media query (theme.css),
 * so to switch without changing the OS setting, this rewrites the condition of that media query.
 * With `all`, the dark rules always apply; with `not all`, they never do. `system` restores the original condition
 */
export type Theme = "system" | "light" | "dark";

const DARK_QUERY = "prefers-color-scheme";

/** The condition before the rewrite */
const original = new WeakMap<CSSMediaRule, string>();

const mediaRules = (rules: CSSRuleList): CSSMediaRule[] => {
  const found: CSSMediaRule[] = [];
  for (const rule of rules) {
    if (rule instanceof CSSMediaRule) {
      found.push(rule);
    }
    // Also searches nested rules (such as `@media` inside `@layer`)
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
      // Cannot read a stylesheet from another origin. It is not the app's CSS
    }
  }
  return found.filter(
    (rule) => original.has(rule) || rule.media.mediaText.includes(DARK_QUERY)
  );
};

/** The new condition of the dark rules. `base` is the condition before the rewrite */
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
