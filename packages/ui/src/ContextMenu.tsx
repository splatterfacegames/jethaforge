import { useId, useLayoutEffect, useRef, useState, type KeyboardEvent } from "react";
import { createPortal } from "react-dom";
import type { ActionPresentation } from "./CommandPalette";
import type { MenuActionItem, MenuSeparatorItem } from "./MenuBar";
import "./styles.css";
import "./context-menu.css";

export type ContextMenuItem = MenuActionItem | MenuSeparatorItem;
export interface ContextMenuProps {
  /** Viewport coordinates, normally MouseEvent.clientX/clientY. Null closes the menu. */
  position: { x: number; y: number } | null;
  onClose: () => void;
  label?: string;
  items: readonly ContextMenuItem[];
  actions: readonly ActionPresentation[];
}

/** A controlled flat action menu. Install ThemeProvider for body-portal tokens. */
export function ContextMenu({ position, onClose, label = "Context menu", items, actions }: ContextMenuProps) {
  const menuRef = useRef<HTMLDivElement>(null);
  const composing = useRef(false);
  const ownsFocus = useRef(false);
  const lastFocusedElement = useRef<HTMLElement | null>(null);
  const closeRef = useRef(onClose);
  closeRef.current = onClose;
  const [point, setPoint] = useState({ x: 0, y: 0 });
  const [focusedId, setFocusedId] = useState<string>();
  const menuId = useId();
  const open = position !== null;
  const actionById = new Map(actions.map(action => [action.id, action]));
  const close = () => { ownsFocus.current = false; closeRef.current(); };
  const enabledButtons = () => Array.from(menuRef.current?.querySelectorAll<HTMLButtonElement>('[role="menuitem"]:not([aria-disabled="true"])') ?? []);

  useLayoutEffect(() => {
    const menu = menuRef.current;
    if (!position || !menu) return;
    const measure = () => {
      const { width, height } = menu.getBoundingClientRect();
      const x = Number.isFinite(position.x) ? position.x : 8;
      const y = Number.isFinite(position.y) ? position.y : 8;
      const next = { x: Math.max(8, Math.min(x, window.innerWidth - width - 8)), y: Math.max(8, Math.min(y, window.innerHeight - height - 8)) };
      setPoint(current => current.x === next.x && current.y === next.y ? current : next);
    };
    measure();
    window.addEventListener("resize", measure);
    const observer = typeof ResizeObserver === "undefined" ? null : new ResizeObserver(measure);
    observer?.observe(menu);
    return () => { window.removeEventListener("resize", measure); observer?.disconnect(); };
  }, [position?.x, position?.y, open, items, actions]);

  useLayoutEffect(() => {
    const menu = menuRef.current;
    if (!open || !menu) return;
    const origin = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    composing.current = false;
    ownsFocus.current = true;
    (enabledButtons()[0] ?? menu).focus({ preventScroll: true });
    const dismissOutside = (event: Event) => {
      if (event.target instanceof Node && !menu.contains(event.target)) close();
    };
    document.addEventListener("pointerdown", dismissOutside, true);
    document.addEventListener("contextmenu", dismissOutside, true);
    return () => {
      ownsFocus.current = false;
      document.removeEventListener("pointerdown", dismissOutside, true);
      document.removeEventListener("contextmenu", dismissOutside, true);
      // Do not steal focus from a dialog opened by the selected action.
      if (origin?.isConnected && (menu.contains(document.activeElement) || document.activeElement === document.body)) origin.focus({ preventScroll: true });
    };
  }, [open]);

  useLayoutEffect(() => {
    const menu = menuRef.current;
    if (!open || !menu || !ownsFocus.current) return;
    const active = document.activeElement;
    // Removing the focused item sends focus to body without a blur event. Only
    // recover that lost focus; never reclaim it from an outside control/dialog.
    if (!menu.contains(active) && (active !== document.body || !lastFocusedElement.current || lastFocusedElement.current.isConnected)) return;
    const buttons = enabledButtons();
    if (!buttons.includes(active as HTMLButtonElement)) (buttons[0] ?? menu).focus({ preventScroll: true });
  }, [open, items, actions]);

  const keyDown = (event: KeyboardEvent<HTMLDivElement>) => {
    if (composing.current || event.nativeEvent.isComposing || event.keyCode === 229) {
      if (event.key === "Enter" || event.key === " ") event.preventDefault();
      return;
    }
    if (event.key === "Escape" || event.key === "Tab") {
      event.preventDefault(); event.stopPropagation(); close(); return;
    }
    if (["ArrowDown", "ArrowUp", "Home", "End"].includes(event.key)) {
      event.preventDefault(); event.stopPropagation();
      const buttons = enabledButtons();
      const current = buttons.indexOf(document.activeElement as HTMLButtonElement);
      const index = event.key === "Home" ? 0 : event.key === "End" ? buttons.length - 1
        : current < 0 ? (event.key === "ArrowDown" ? 0 : buttons.length - 1)
        : (current + (event.key === "ArrowDown" ? 1 : -1) + buttons.length) % buttons.length;
      buttons[index]?.focus();
    }
  };

  if (!open || typeof document === "undefined") return null;
  return createPortal(<div ref={menuRef} role="menu" aria-label={label} tabIndex={-1}
    className="atelier-menu-popup atelier-context-menu" style={{ left: point.x, top: point.y }}
    onFocusCapture={event => { ownsFocus.current = true; lastFocusedElement.current = event.target; }}
    onBlurCapture={event => { if (event.relatedTarget instanceof Node && !event.currentTarget.contains(event.relatedTarget)) ownsFocus.current = false; }}
    onKeyDown={keyDown} onCompositionStart={() => { composing.current = true; }} onCompositionEnd={() => { composing.current = false; }}>
    {items.map((item, index) => {
      if (item.kind === "separator") return <div key={item.id} role="separator" className="atelier-menu-popup__separator" />;
      const action = actionById.get(item.actionId);
      if (!action) return null;
      const descriptionId = `${menuId}-${index}-reason`;
      return <button key={item.id} type="button" role="menuitem" tabIndex={focusedId === item.id && !action.disabled ? 0 : -1}
        aria-label={action.label} aria-disabled={action.disabled || undefined} aria-describedby={action.disabledReason ? descriptionId : undefined}
        onFocus={() => setFocusedId(item.id)} onClick={() => { if (action.disabled || composing.current) return; close(); void action.onInvoke(); }}>
        <span>{action.label}</span>{action.shortcut && <kbd>{action.shortcut}</kbd>}
        {action.disabledReason && <small id={descriptionId}>{action.disabledReason}</small>}
      </button>;
    })}
  </div>, document.body);
}
