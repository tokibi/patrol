import { useEffect, useState } from "react";

const COPIED_RESET_MS = 1500;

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

  const copy = (text: string) => {
    navigator.clipboard?.writeText(text).catch(() => {
      // クリップボードが使えない環境でも握りつぶす
    });
    setCopied(true);
  };

  return { copied, copy };
};
