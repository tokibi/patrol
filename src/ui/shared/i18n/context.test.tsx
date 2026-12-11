import { describe, expect, it } from "vitest";

import { renderHtml } from "../ui/render-text";
import { LocaleProvider, useLocale, useMessages } from "./index";

const Probe = () => (
  <span>
    {useLocale()}:{useMessages().common.cancel}
  </span>
);

describe("i18n context", () => {
  it("falls back to Japanese outside a provider", () => {
    expect(renderHtml(<Probe />)).toContain("ja:キャンセル");
  });

  it("gives the messages of the provider's locale", () => {
    expect(
      renderHtml(
        <LocaleProvider locale="en">
          <Probe />
        </LocaleProvider>
      )
    ).toContain("en:Cancel");
  });
});
