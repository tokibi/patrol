import { createContext, useContext } from "react";
import type { ReactNode } from "react";

import type { Locale } from "../core";
import { en } from "./messages/en";
import { ja } from "./messages/ja";
import type { Messages } from "./messages/ja";

const CATALOGS: Record<Locale, Messages> = { en, ja };

export const messagesFor = (locale: Locale): Messages => CATALOGS[locale];

const LocaleContext = createContext<Locale>("ja");

export const LocaleProvider = ({
  locale,
  children,
}: {
  locale: Locale;
  children: ReactNode;
}) => (
  <LocaleContext.Provider value={locale}>{children}</LocaleContext.Provider>
);

export const useLocale = (): Locale => useContext(LocaleContext);

export const useMessages = (): Messages => messagesFor(useLocale());
