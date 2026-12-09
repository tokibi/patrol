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
  /** Formの外のポップアップ。値の左に面があり、幅は最も広い項目に合わせる */
  bordered?: boolean;
  label: string;
  onChange: (value: V) => void;
}

/** メニューの1項目の高さと、上下の余白。ポップアップが開く位置の計算に使う */
const ITEM_HEIGHT = 24;
const MENU_PADDING = 5;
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
 * ポップアップボタン(SwiftUIのPicker)。開いた状態はこの部品が持ち、選ぶとその値を `onChange` で渡す。
 * メニューはNSMenuをHTMLで近似したもので、選択中の項目がボタンの値の上に重なるように開く
 */
export const PopupButton = <V,>({
  options,
  value,
  fallbackLabel = "",
  bordered = false,
  label,
  onChange,
}: PopupButtonProps<V>) => {
  const button = useRef<HTMLButtonElement>(null);
  const [open, setOpen] = useState(false);
  // ボタンを押してメニューを閉じたとき、続くclickで開き直さない
  const skipClick = useRef(false);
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
        data-open={open || undefined}
        data-popup=""
        onClick={() => {
          if (skipClick.current) {
            skipClick.current = false;
            return;
          }
          setOpen(true);
        }}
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
          <span>{current?.label ?? fallbackLabel}</span>
        )}
        <span className="popup-badge">{CHEVRONS}</span>
      </button>
      {open &&
        createPortal(
          <Menu
            anchor={button}
            onAnchorPress={() => {
              skipClick.current = true;
              window.addEventListener(
                "pointerup",
                () =>
                  setTimeout(() => {
                    skipClick.current = false;
                  }, 0),
                { once: true }
              );
            }}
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

interface MenuProps<V> {
  anchor: RefObject<HTMLElement | null>;
  options: PopupOption<V>[];
  selectedIndex: number;
  onPick: (value: V) => void;
  onClose: () => void;
  /** メニューを開いたボタンが押された(メニューの外の押下として、閉じる) */
  onAnchorPress: () => void;
}

const Menu = <V,>({
  anchor,
  options,
  selectedIndex,
  onPick,
  onClose,
  onAnchorPress,
}: MenuProps<V>) => {
  const menu = useRef<HTMLDivElement>(null);
  const [active, setActive] = useState(Math.max(selectedIndex, 0));
  // キー操作は、開いたときのメニューの状態を最新に保って読む
  const state = useRef({ active, options, onPick, onClose, onAnchorPress });
  useLayoutEffect(() => {
    state.current = { active, options, onPick, onClose, onAnchorPress };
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
      if (anchor.current?.contains(target)) {
        state.current.onAnchorPress();
      }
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
  }, [anchor]);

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
