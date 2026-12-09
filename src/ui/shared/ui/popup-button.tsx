import { useEffect, useLayoutEffect, useRef, useState } from "react";
import type { RefObject } from "react";
import { createPortal } from "react-dom";

import { cx } from "./cx";

interface PopupOption<V> {
  value: V;
  label: string;
}

interface PopupButtonProps<V> {
  options: PopupOption<V>[];
  value: V;
  /** `value` が選択肢にないときに、ボタンに出す文字 */
  fallbackLabel?: string;
  /** 影付きのコンパクトなポップアップ(設定画面のホスト行・削除フッタなど) */
  bordered?: boolean;
  /** 親のグリッド列いっぱいへ広げる(クエリ設定の2カラムフォーム用) */
  fullWidth?: boolean;
  label: string;
  onChange: (value: V) => void;
}

/** メニューの1項目の高さと、上下の余白。ポップアップが開く位置の計算に使う */
const ITEM_HEIGHT = 26;
const MENU_PADDING = 4;
/** 画面の端から空ける距離 */
const EDGE = 8;

const CHEVRONS = (
  <svg aria-hidden="true" height="11" viewBox="0 0 8 11" width="8">
    <path
      d="M0.9 4.1 4 1l3.1 3.1M0.9 6.9 4 10l3.1-3.1"
      fill="none"
      stroke="currentColor"
      strokeLinecap="round"
      strokeLinejoin="round"
      strokeWidth="1.4"
    />
  </svg>
);

/**
 * ポップアップボタン。開いた状態はこの部品が持ち、選ぶとその値を `onChange` で渡す。
 * メニューは選択中の項目がボタンの値の上に重なるように開く
 */
export const PopupButton = <V,>({
  options,
  value,
  fallbackLabel = "",
  bordered = false,
  fullWidth = false,
  label,
  onChange,
}: PopupButtonProps<V>) => {
  const button = useRef<HTMLButtonElement>(null);
  const [open, setOpen] = useState(false);
  const selectedIndex = options.findIndex((option) => option.value === value);
  const current = options[selectedIndex];

  return (
    <>
      <button
        aria-expanded={open}
        aria-haspopup="menu"
        aria-label={`${label}: ${current?.label ?? fallbackLabel}`}
        className="popup"
        data-bordered={bordered || undefined}
        data-full={fullWidth || undefined}
        data-open={open || undefined}
        data-popup=""
        onClick={() => setOpen(true)}
        ref={button}
        type="button"
      >
        {bordered ? (
          <span className="popup-value">
            {options.map((option) => (
              <span
                data-sizer={option === current ? undefined : ""}
                key={String(option.value)}
              >
                {option.label}
              </span>
            ))}
            {current === undefined && <span>{fallbackLabel}</span>}
          </span>
        ) : (
          <span className="min-w-0 truncate">
            {current?.label ?? fallbackLabel}
          </span>
        )}
        <span className="popup-badge">{CHEVRONS}</span>
      </button>
      {open &&
        createPortal(
          <Menu
            anchor={button}
            onClose={() => setOpen(false)}
            onPick={(picked) => {
              setOpen(false);
              onChange(picked);
            }}
            options={options}
            selectedIndex={selectedIndex}
          />,
          document.body
        )}
    </>
  );
};

/** 押下に続くclickを、どこにも届けない。クリックが起きないまま離された場合に備えて、離した直後に外す */
const swallow = (event: MouseEvent) => {
  event.stopPropagation();
  event.preventDefault();
};

const swallowNextClick = () => {
  document.addEventListener("click", swallow, { capture: true, once: true });
  window.addEventListener(
    "pointerup",
    () =>
      setTimeout(
        () => document.removeEventListener("click", swallow, { capture: true }),
        0
      ),
    { once: true }
  );
};

interface MenuProps<V> {
  anchor: RefObject<HTMLElement | null>;
  options: PopupOption<V>[];
  selectedIndex: number;
  onPick: (value: V) => void;
  onClose: () => void;
}

const Menu = <V,>({
  anchor,
  options,
  selectedIndex,
  onPick,
  onClose,
}: MenuProps<V>) => {
  const menu = useRef<HTMLDivElement>(null);
  const [active, setActive] = useState(Math.max(selectedIndex, 0));
  // キー操作は、開いたときのメニューの状態を最新に保って読む
  const state = useRef({ active, options, onPick, onClose });
  useLayoutEffect(() => {
    state.current = { active, options, onPick, onClose };
  });

  // ポップアップ(プルダウンではなく)は、選択中の項目がボタンの値の上に重なるように開く
  useLayoutEffect(() => {
    const element = menu.current;
    const button = anchor.current;
    if (!(element && button)) {
      return;
    }
    const a = button.getBoundingClientRect();
    const { width, height } = element.getBoundingClientRect();
    const top =
      a.top +
      a.height / 2 -
      (MENU_PADDING +
        Math.max(selectedIndex, 0) * ITEM_HEIGHT +
        ITEM_HEIGHT / 2);
    const left = a.right - width + 6;
    element.style.top = `${Math.round(
      Math.max(EDGE, Math.min(top, window.innerHeight - EDGE - height))
    )}px`;
    element.style.left = `${Math.round(
      Math.max(EDGE, Math.min(left, window.innerWidth - EDGE - width))
    )}px`;
    element.style.visibility = "visible";
  }, [anchor, selectedIndex]);

  // メニューが開いている間は、キーとメニューの外の押下を、ダイアログや画面より先に受ける
  useEffect(() => {
    const onPointerDown = (event: PointerEvent) => {
      const target = event.target as Node;
      if (menu.current?.contains(target)) {
        return;
      }
      // NSMenuと同じく、メニューの外の押下は、メニューを閉じるだけで、その下の要素には届かない
      // (ボタン自身を押したときに開き直さず、背景を押してもダイアログが閉じない)
      event.stopPropagation();
      event.preventDefault();
      swallowNextClick();
      state.current.onClose();
    };
    const onKeyDown = (event: KeyboardEvent) => {
      const {
        active: index,
        options: items,
        onPick: pick,
        onClose: close,
      } = state.current;
      if (event.key === "Escape") {
        event.stopImmediatePropagation();
        event.preventDefault();
        close();
      } else if (event.key === "ArrowDown") {
        event.preventDefault();
        setActive((index + 1) % items.length);
      } else if (event.key === "ArrowUp") {
        event.preventDefault();
        setActive((index - 1 + items.length) % items.length);
      } else if (event.key === "Enter" || event.key === " ") {
        event.preventDefault();
        event.stopImmediatePropagation();
        pick(items[index].value);
      }
    };
    document.addEventListener("pointerdown", onPointerDown, true);
    document.addEventListener("keydown", onKeyDown, true);
    return () => {
      document.removeEventListener("pointerdown", onPointerDown, true);
      document.removeEventListener("keydown", onKeyDown, true);
    };
  }, []);

  return (
    <div
      className="menu rounded-dialog text-body"
      ref={menu}
      role="menu"
      // 位置を決めるまで見せない
      style={{ visibility: "hidden" }}
    >
      {options.map((option, index) => (
        // oxlint-disable-next-line jsx-a11y/click-events-have-key-events -- キーはメニュー全体で受ける
        <div
          className={cx("menu-item")}
          data-highlighted={index === active || undefined}
          key={String(option.value)}
          onClick={(event) => {
            event.stopPropagation();
            onPick(option.value);
          }}
          onPointerMove={() => setActive(index)}
          role="menuitem"
          tabIndex={-1}
        >
          <span className="menu-check">
            {index === selectedIndex ? "✓" : ""}
          </span>
          <span>{option.label}</span>
        </div>
      ))}
    </div>
  );
};
