/** 表示言語と文言の公開API。画面の文字列は、ここのカタログから引く */
export { LocaleProvider, messagesFor, useLocale, useMessages } from "./context";
export type { Messages } from "./messages/ja";
export { settingsFileErrorText } from "./settings-file-error";
