# Context menus

Import `ContextMenu`, `ContextMenuItem`, and `ContextMenuProps` from `@jethac/tools-frontend-stack/ui` for a controlled, flat menu positioned at viewport coordinates. Install `ThemeProvider` at the app root so the body portal receives shared theme tokens.

```tsx
const [position, setPosition] = useState<{ x: number; y: number } | null>(null);

<div onContextMenu={event => {
  event.preventDefault();
  setPosition({ x: event.clientX, y: event.clientY });
}}>
  File
</div>
<ContextMenu
  position={position}
  onClose={() => setPosition(null)}
  label="File actions"
  items={[
    { id: "export", actionId: "file.export" },
    { id: "divider", kind: "separator" },
    { id: "remove", actionId: "file.remove" },
  ]}
  actions={actions}
/>
```

Items reuse the existing `MenuActionItem` and `MenuSeparatorItem` types; submenus are not part of this API. Actions use `ActionPresentation`, including `label`, `shortcut`, `disabled`, `disabledReason`, and `onInvoke`. Missing actions are omitted. Disabled entries remain visible and cannot invoke callbacks; arrow navigation skips them.

The menu focuses its first enabled item when opened, supports wrapping Up/Down and Home/End navigation, and closes on Escape, Tab, or outside pointer interaction. Composition events and IME key signals suppress menu keyboard commands. Selecting an enabled action requests closure before invoking its callback. Callers must set `position` to `null` to close; callbacks may also request closure. Focus returns to the opener unless focus has already moved to another control, such as a dialog opened by an action.

The menu clamps its measured position within the viewport and adjusts on resize. Oversized menus scroll within the viewport. Recreating the items or close callback during normal rerenders does not reset keyboard focus.
