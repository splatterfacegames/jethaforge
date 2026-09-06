import { useEffect, useRef, useState, type KeyboardEvent } from "react";
import type { ActionPresentation } from "./CommandPalette";

export interface MenuActionItem {
  id: string;
  actionId: string;
  kind?: "action";
}
export interface MenuSeparatorItem { id: string; kind: "separator"; }
export interface MenuSubmenuItem { id: string; kind: "submenu"; label: string; items: readonly MenuItem[]; }
export type MenuItem = MenuActionItem | MenuSeparatorItem | MenuSubmenuItem;
export interface MenuDefinition { id: string; label: string; items: readonly MenuItem[]; }
export interface MenuBarProps { menus: readonly MenuDefinition[]; actions: readonly ActionPresentation[]; className?: string; }

export function MenuBar({ menus, actions, className = "" }: MenuBarProps) {
  const [openMenu, setOpenMenu] = useState<string>();
  const [openSubmenus, setOpenSubmenus] = useState<string[]>([]);
  const pendingFocus = useRef<string | undefined>(undefined);
  const triggerRefs = useRef(new Map<string, HTMLButtonElement>());
  const itemRefs = useRef(new Map<string, HTMLButtonElement>());
  const actionById = new Map(actions.map((action) => [action.id, action]));
  useEffect(() => {
    if (!pendingFocus.current) return;
    const target = itemRefs.current.get(pendingFocus.current);
    pendingFocus.current = undefined;
    target?.focus();
  }, [openMenu, openSubmenus]);
  const close = (restore = true) => {
    const previous = openMenu;
    setOpenMenu(undefined);
    setOpenSubmenus([]);
    if (restore && previous) triggerRefs.current.get(previous)?.focus();
  };
  const open = (menu: MenuDefinition, direction: "first" | "last" = "first") => {
    setOpenMenu(menu.id);
    setOpenSubmenus([]);
    const entries = menu.items.filter((item): item is Exclude<MenuItem, MenuSeparatorItem> => item.kind !== "separator");
    const target = direction === "first" ? entries[0] : entries.at(-1);
    pendingFocus.current = target ? `${menu.id}/${target.id}` : undefined;
  };
  const moveMenu = (fromId: string, offset: number) => {
    const index = menus.findIndex((menu) => menu.id === fromId);
    const next = menus[(index + offset + menus.length) % menus.length];
    if (next) open(next);
  };
  const onAction = (action: ActionPresentation) => {
    if (action.disabled) return;
    void action.onInvoke();
    close();
  };
  const openSubmenu = (path: string) => setOpenSubmenus((current) => current.includes(path) ? current : [...current, path]);
  const toggleSubmenu = (path: string) => setOpenSubmenus((current) => current.includes(path)
    ? current.filter((entry) => entry !== path && !entry.startsWith(`${path}/`))
    : [...current, path]);
  const closeSubmenu = (path: string) => setOpenSubmenus((current) => current.filter((entry) => entry !== path && !entry.startsWith(`${path}/`)));
  return <nav aria-label="Application menus" className={`atelier-menu-bar ${className}`.trim()} role="menubar">
    {menus.map((menu) => <div key={menu.id} className="atelier-menu-bar__menu">
      <button ref={(node) => { if (node) triggerRefs.current.set(menu.id, node); }} type="button" role="menuitem" aria-haspopup="menu" aria-expanded={openMenu === menu.id} onClick={() => openMenu === menu.id ? close() : open(menu)} onKeyDown={(event) => {
        if (event.nativeEvent.isComposing) return;
        if (event.key === "ArrowDown" || event.key === "Enter" || event.key === " ") { event.preventDefault(); open(menu); }
        if (event.key === "ArrowUp") { event.preventDefault(); open(menu, "last"); }
        if (event.key === "ArrowRight") { event.preventDefault(); moveMenu(menu.id, 1); }
        if (event.key === "ArrowLeft") { event.preventDefault(); moveMenu(menu.id, -1); }
        if (event.key === "Escape") { event.preventDefault(); close(); }
      }}>{menu.label}</button>
      {openMenu === menu.id ? <MenuPopup menuId={menu.id} items={menu.items} actions={actionById} refs={itemRefs.current} openSubmenus={openSubmenus} onToggleSubmenu={toggleSubmenu} onOpenSubmenu={openSubmenu} onCloseSubmenu={closeSubmenu} onClose={close} onMoveMenu={(offset) => moveMenu(menu.id, offset)} onAction={onAction} /> : null}
    </div>)}
  </nav>;
}

function MenuPopup({ menuId, items, actions, refs, openSubmenus, onToggleSubmenu, onOpenSubmenu, onCloseSubmenu, onClose, onMoveMenu, onAction, parentItemKey }: {
  menuId: string; items: readonly MenuItem[]; actions: Map<string, ActionPresentation>; refs: Map<string, HTMLButtonElement>; openSubmenus: readonly string[]; onToggleSubmenu(path: string): void; onOpenSubmenu(path: string): void; onCloseSubmenu(path: string): void; onClose(): void; onMoveMenu(offset: number): void; onAction(action: ActionPresentation): void; parentItemKey?: string;
}) {
  const actionable = items.filter((item): item is Exclude<MenuItem, MenuSeparatorItem> => item.kind !== "separator");
  const keyFor = (id: string) => `${menuId}/${id}`;
  const focusRelative = (current: string, offset: number) => {
    const index = actionable.findIndex((item) => item.id === current);
    const next = actionable[(index + offset + actionable.length) % actionable.length];
    if (next) refs.get(keyFor(next.id))?.focus();
  };
  const itemKeyDown = (event: KeyboardEvent<HTMLButtonElement>, item: Exclude<MenuItem, MenuSeparatorItem>) => {
    if (event.nativeEvent.isComposing) return;
    if (event.key === "ArrowDown") { event.preventDefault(); focusRelative(item.id, 1); }
    if (event.key === "ArrowUp") { event.preventDefault(); focusRelative(item.id, -1); }
    if (event.key === "ArrowRight") { event.preventDefault(); if (item.kind === "submenu") { const childKey = `${keyFor(item.id)}/${item.items.find((child) => child.kind !== "separator")?.id}`; onOpenSubmenu(keyFor(item.id)); setTimeout(() => refs.get(childKey)?.focus()); } else onMoveMenu(1); }
    if (event.key === "ArrowLeft") { event.preventDefault(); if (parentItemKey) { onCloseSubmenu(menuId); refs.get(parentItemKey)?.focus(); } else onMoveMenu(-1); }
    if (event.key === "Escape") { event.preventDefault(); onClose(); }
  };
  return <div className="atelier-menu-popup" role="menu" aria-label={menuId}>
    {items.map((item) => {
      if (item.kind === "separator") return <div key={item.id} role="separator" className="atelier-menu-popup__separator" />;
      if (item.kind === "submenu") { const submenuKey = keyFor(item.id); const isOpen = openSubmenus.includes(submenuKey); return <div key={item.id} className="atelier-menu-popup__submenu"><button ref={(node) => { if (node) refs.set(submenuKey, node); }} type="button" role="menuitem" aria-haspopup="menu" aria-expanded={isOpen} onClick={() => onToggleSubmenu(submenuKey)} onKeyDown={(event) => itemKeyDown(event, item)}>{item.label}</button>{isOpen ? <MenuPopup menuId={submenuKey} items={item.items} actions={actions} refs={refs} openSubmenus={openSubmenus} onToggleSubmenu={onToggleSubmenu} onOpenSubmenu={onOpenSubmenu} onCloseSubmenu={onCloseSubmenu} onClose={onClose} onMoveMenu={onMoveMenu} onAction={onAction} parentItemKey={submenuKey} /> : null}</div>; }
      const action = actions.get(item.actionId);
      if (!action) return null;
      return <button key={item.id} ref={(node) => { if (node) refs.set(keyFor(item.id), node); }} type="button" role="menuitem" aria-disabled={action.disabled || undefined} title={action.disabledReason} onClick={() => onAction(action)} onKeyDown={(event) => { itemKeyDown(event, item); if ((event.key === "Enter" || event.key === " ") && !event.nativeEvent.isComposing) { event.preventDefault(); onAction(action); } }}><span>{action.label}</span>{action.shortcut ? <kbd>{action.shortcut}</kbd> : null}{action.disabledReason ? <small>{action.disabledReason}</small> : null}</button>;
    })}
  </div>;
}
