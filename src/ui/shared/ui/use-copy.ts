import { useEffect, useState } from "react";

const COPIED_RESET_MS = 1500;

/**
 * Writes to the clipboard. Returns true only when the write succeeded.
 * Returns false in an environment with no clipboard (`navigator.clipboard` is undefined) or when the write is rejected
 */
export const writeToClipboard = async (text: string): Promise<boolean> => {
  if (!navigator.clipboard) {
    return false;
  }
  try {
    await navigator.clipboard.writeText(text);
    return true;
  } catch {
    return false;
  }
};

/** A hook that copies to the clipboard and keeps the "コピー済み" display for a fixed time */
export const useCopyFeedback = () => {
  const [copied, setCopied] = useState(false);

  useEffect(() => {
    if (!copied) {
      return;
    }
    const timer = setTimeout(() => setCopied(false), COPIED_RESET_MS);
    return () => clearTimeout(timer);
  }, [copied]);

  // Shows the copied display only after the write succeeds (it does not show "済" when the write failed)
  const copy = async (text: string) => {
    if (await writeToClipboard(text)) {
      setCopied(true);
    }
  };

  return { copied, copy };
};
