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
  /** The text the button shows when `value` is not among the options */
  fallbackLabel?: string;
  /** A compact popup with a shadow (such as the host row and the delete footer on the settings screen) */
  bordered?: boolean;
  /** Stretches to fill the parent's grid column (for the two-column form of the query settings) */
  fullWidth?: boolean;
  label: string;
  onChange: (value: V) => void;
}

/** The height of one menu item and the vertical padding. Used to compute where the popup opens */
const ITEM_HEIGHT = 26;
const MENU_PADDING = 4;
/** The distance kept from the screen edge */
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
 * A popup button. This component owns the open state, and when one is chosen it passes the value through `onChange`.
 * The menu opens so that the selected item overlaps the button's value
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

/** Delivers the click that follows a press to nowhere. In case the pointer is released without a click happening, it is removed right after the release */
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
  // Key handling keeps the state of the open menu up to date and reads it
  const state = useRef({ active, options, onPick, onClose });
  useLayoutEffect(() => {
    state.current = { active, options, onPick, onClose };
  });

  // A popup (not a pull-down) opens so that the selected item overlaps the button's value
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

  // While the menu is open, it receives keys and presses outside the menu before the dialog or the screen does
  useEffect(() => {
    const onPointerDown = (event: PointerEvent) => {
      const target = event.target as Node;
      if (menu.current?.contains(target)) {
        return;
      }
      // As with NSMenu, a press outside the menu only closes the menu and does not reach the element underneath
      // (it does not reopen when the button itself is pressed, and pressing the background does not close the dialog)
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
      // Hidden until the position is decided
      style={{ visibility: "hidden" }}
    >
      {options.map((option, index) => (
        // oxlint-disable-next-line jsx-a11y/click-events-have-key-events -- the menu as a whole receives keys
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
