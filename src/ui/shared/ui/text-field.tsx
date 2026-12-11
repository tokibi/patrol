import { useEffect, useRef } from "react";

interface TextFieldProps {
  /** The value the core owns. While typing, this field's draft goes ahead */
  value: string;
  placeholder?: string;
  /** A search query field */
  monospace?: boolean;
  /** Makes it a multi-line textarea */
  multiline?: boolean;
  rows?: number;
  align?: "left" | "right";
  label: string;
  autoFocus?: boolean;
  /** Passes the whole input on every character */
  onChange: (text: string) => void;
  /** Return. Only a field used as a confirm signal passes it */
  onSubmit?: () => void;
}

/**
 * A text input field. The input is a draft owned by the field, and every change is passed to the core with `onChange`.
 * The core's value comes back asynchronously, so overwriting with the value while the user is typing (focused) would bring back the characters just typed.
 * So the core's value is reflected in the field only when it does not have focus
 */
export const TextField = ({
  value,
  placeholder,
  monospace = false,
  multiline = false,
  rows = 4,
  align = "left",
  label,
  autoFocus,
  onChange,
  onSubmit,
}: TextFieldProps) => {
  const input = useRef<HTMLInputElement>(null);
  const textarea = useRef<HTMLTextAreaElement>(null);

  useEffect(() => {
    const element = multiline ? textarea.current : input.current;
    if (element && document.activeElement !== element) {
      element.value = value;
    }
  }, [multiline, value]);

  useEffect(() => {
    if (autoFocus) {
      (multiline ? textarea.current : input.current)?.focus();
    }
  }, [autoFocus, multiline]);

  if (multiline) {
    return (
      <textarea
        aria-label={label}
        autoComplete="off"
        className="text-field"
        data-align={align}
        data-monospace={monospace || undefined}
        defaultValue={value}
        onChange={(event) => onChange(event.currentTarget.value)}
        placeholder={placeholder}
        ref={textarea}
        rows={rows}
        spellCheck={false}
      />
    );
  }

  return (
    <input
      aria-label={label}
      autoComplete="off"
      className="text-field"
      data-align={align}
      data-monospace={monospace || undefined}
      defaultValue={value}
      onChange={(event) => onChange(event.currentTarget.value)}
      onKeyDown={(event) => {
        // Return that confirms an IME composition is not treated as a confirm of the field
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
