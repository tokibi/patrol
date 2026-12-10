import { useEffect, useState } from "react";

const COPIED_RESET_MS = 1500;

/**
 * クリップボードへ書き込む。書き込めたときだけ true を返す。
 * クリップボードがない環境(`navigator.clipboard` が未定義)や、書き込みの拒否では false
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

/** クリップボードへのコピーと、一定時間だけ「コピー済み」表示を保つフック */
export const useCopyFeedback = () => {
  const [copied, setCopied] = useState(false);

  useEffect(() => {
    if (!copied) {
      return;
    }
    const timer = setTimeout(() => setCopied(false), COPIED_RESET_MS);
    return () => clearTimeout(timer);
  }, [copied]);

  // コピー済みの表示は、書き込めたあとだけ出す(書き込めないのに「済」と出さない)
  const copy = async (text: string) => {
    if (await writeToClipboard(text)) {
      setCopied(true);
    }
  };

  return { copied, copy };
};
