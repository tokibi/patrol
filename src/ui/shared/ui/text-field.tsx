import { useEffect, useRef } from "react";

interface TextFieldProps {
  /** コアが持つ値。入力中は、この欄の下書きが先に進む */
  value: string;
  placeholder?: string;
  /** 検索式の欄 */
  monospace?: boolean;
  align?: "left" | "right";
  label: string;
  autoFocus?: boolean;
  /** 1文字ごとに、入力全体を渡す */
  onChange: (text: string) => void;
  /** Return。確定の合図として使う欄だけが渡す */
  onSubmit?: () => void;
}

/**
 * 枠なしのテキストフィールド。入力は欄自身が持つ下書きで、変更のたびに `onChange` でコアへ渡す。
 * コアの値の返りは非同期のため、入力中(フォーカス中)に値で上書きすると、打った文字が戻ってしまう。
 * そのため、コアの値は、フォーカスがないときだけ欄に反映する
 */
export const TextField = ({
  value,
  placeholder,
  monospace = false,
  align = "right",
  label,
  autoFocus,
  onChange,
  onSubmit,
}: TextFieldProps) => {
  const input = useRef<HTMLInputElement>(null);
  useEffect(() => {
    const element = input.current;
    if (element && document.activeElement !== element) {
      element.value = value;
    }
  }, [value]);
  useEffect(() => {
    if (autoFocus) {
      input.current?.focus();
    }
  }, [autoFocus]);

  return (
    <input
      aria-label={label}
      autoComplete="off"
      className="text-field"
      data-monospace={monospace || undefined}
      data-align={align}
      defaultValue={value}
      onChange={(event) => onChange(event.currentTarget.value)}
      onKeyDown={(event) => {
        // 変換の確定のReturnは、欄の確定として扱わない
        if (
          onSubmit &&
          event.key === "Enter" &&
          !event.nativeEvent.isComposing
        ) {
          event.stopPropagation();
          onSubmit();
        }
      }}
      placeholder={placeholder}
      ref={input}
      spellCheck={false}
      type="text"
    />
  );
};
