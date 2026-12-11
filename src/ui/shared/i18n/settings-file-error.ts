import type { Locale, SettingsFileError, SettingsFileErrorKind } from "../core";
import { messagesFor } from "./context";
import type { Messages } from "./messages/ja";

type Kind<T extends SettingsFileErrorKind["type"]> = Extract<
  SettingsFileErrorKind,
  { type: T }
>;
type SettingsFileMessages = Messages["settingsFile"];

const KIND_TEXT: {
  [T in SettingsFileErrorKind["type"]]: (
    kind: Kind<T>,
    t: SettingsFileMessages
  ) => string;
} = {
  writeFailed: (kind, t) => t.writeFailed(kind.detail),
  notUtf8: (_, t) => t.notUtf8,
  queryHostMissing: (kind, t) => t.queryHostMissing(kind.query),
  empty: (_, t) => t.empty,
  syntax: (kind, t) => t.syntax(kind.problem),
  duplicateKeys: (kind, t) => t.duplicateKeys(kind.keys),
  notMapping: (kind, t) => t.notMapping(kind.context),
  unknownKey: (kind, t) => t.unknownKey(kind.context, kind.key, kind.allowed),
  missingKey: (kind, t) => t.missingKey(kind.context, kind.key),
  notList: (kind, t) => t.notList(kind.key),
  notString: (kind, t) => t.notString(kind.key),
  emptyValue: (kind, t) => t.emptyValue(kind.key),
  notBool: (kind, t) => t.notBool(kind.key),
  notUuid: (kind, t) => t.notUuid(kind.key),
  duplicateId: (kind, t) => t.duplicateId(kind.key, kind.id),
  versionNotInteger: (_, t) => t.versionNotInteger,
  unsupportedVersion: (kind, t) =>
    t.unsupportedVersion(kind.version, kind.supported),
  tooManyQueries: (kind, t) => t.tooManyQueries(kind.max),
  invalidHostname: (kind, t) => t.invalidHostname(kind.hostname),
};

const kindText = <T extends SettingsFileErrorKind["type"]>(
  kind: Kind<T>,
  locale: Locale
): string => KIND_TEXT[kind.type](kind, messagesFor(locale).settingsFile);

/** The sentence for a settings file error. If there is a line number, it goes first */
export const settingsFileErrorText = (
  error: SettingsFileError,
  locale: Locale
): string => {
  const prefix =
    error.line === null
      ? ""
      : messagesFor(locale).settingsFile.line(error.line);
  return `${prefix}${kindText(error.kind, locale)}`;
};
