import { Search, X } from "lucide-react";
import { useEffect, useId, useMemo, useRef, useState } from "react";

export interface ActionPresentation {
  /** Stable application action identifier for presentation and callbacks. */
  id: string;
  label: string;
  aliases?: readonly string[];
  shortcut?: string;
  group?: string;
  disabled?: boolean;
  disabledReason?: string | undefined;
  onInvoke: () => void | Promise<void>;
}

export interface CommandPaletteProps {
  actions: readonly ActionPresentation[];
  open: boolean;
  onOpenChange: (open: boolean) => void;
}

function focusableElements(container: HTMLElement) {
  return Array.from(container.querySelectorAll<HTMLElement>(
    'button:not([disabled]):not([tabindex="-1"]), input:not([disabled]), [href], select:not([disabled]), textarea:not([disabled]), [tabindex]:not([tabindex="-1"])',
  ));
}

export function CommandPalette({ actions, open, onOpenChange }: CommandPaletteProps) {
  const [query, setQuery] = useState("");
  const [activeActionId, setActiveActionId] = useState<string | null>(null);
  const inputRef = useRef<HTMLInputElement>(null);
  const dialogRef = useRef<HTMLElement>(null);
  const restoreFocusRef = useRef<HTMLElement | null>(null);
  const listId = useId();
  const visibleActions = useMemo(() => {
    const normalized = query.trim().toLocaleLowerCase();
    if (!normalized) return actions;
    return actions.filter((action) => [action.label, ...(action.aliases ?? [])]
      .some((term) => term.toLocaleLowerCase().includes(normalized)));
  }, [actions, query]);
  const enabledActions = visibleActions.filter((action) => !action.disabled);
  const enabledActionSignature = JSON.stringify(enabledActions.map((action) => action.id));

  useEffect(() => {
    setActiveActionId(null);
  }, [open, query]);

  // Consumers commonly rebuild action objects as their own state changes. Keep a
  // keyboard selection when its stable, still-enabled action ID remains present,
  // while refusing to invoke an action that was removed or disabled.
  useEffect(() => {
    setActiveActionId((current) => current && enabledActions.some((action) => action.id === current) ? current : null);
  }, [enabledActionSignature]);

  useEffect(() => {
    if (open) {
      restoreFocusRef.current = document.activeElement instanceof HTMLElement ? document.activeElement : null;
      setQuery("");
      inputRef.current?.focus();
      return;
    }
    const opener = restoreFocusRef.current;
    restoreFocusRef.current = null;
    queueMicrotask(() => {
      const activeElement = document.activeElement;
      if (!activeElement || activeElement === document.body || activeElement === document.documentElement || activeElement.closest(".atelier-palette")) {
        opener?.focus();
      }
    });
  }, [open]);

  if (!open) return null;
  const close = () => onOpenChange(false);
  const invoke = (action: ActionPresentation) => {
    if (action.disabled) return;
    action.onInvoke();
    close();
  };
  const moveActiveAction = (direction: 1 | -1) => {
    if (!enabledActions.length) return;
    const activeIndex = enabledActions.findIndex((action) => action.id === activeActionId);
    const nextIndex = activeIndex === -1
      ? (direction === 1 ? 0 : enabledActions.length - 1)
      : (activeIndex + direction + enabledActions.length) % enabledActions.length;
    setActiveActionId(enabledActions[nextIndex].id);
  };
  const onDialogKeyDown = (event: React.KeyboardEvent<HTMLElement>) => {
    if (event.nativeEvent.isComposing) return;
    if (event.key === "Escape") {
      event.preventDefault();
      close();
      return;
    }
    if (event.key === "Tab") {
      const dialog = dialogRef.current;
      if (!dialog) return;
      const targets = focusableElements(dialog);
      const first = targets[0];
      const last = targets.at(-1);
      if (!first || !last) return;
      if (event.shiftKey && document.activeElement === first) {
        event.preventDefault();
        last.focus();
      } else if (!event.shiftKey && document.activeElement === last) {
        event.preventDefault();
        first.focus();
      }
      return;
    }
    if (event.key === "ArrowDown" || event.key === "ArrowUp") {
      event.preventDefault();
      moveActiveAction(event.key === "ArrowDown" ? 1 : -1);
      return;
    }
    if (event.key === "Enter" && event.target === inputRef.current) {
      const activeAction = enabledActions.find((action) => action.id === activeActionId);
      if (activeAction) {
        event.preventDefault();
        invoke(activeAction);
      }
    }
  };

  return (
    <div className="atelier-palette-backdrop" onMouseDown={close}>
      <section
        ref={dialogRef}
        className="atelier-palette"
        role="dialog"
        aria-modal="true"
        aria-label="Command palette"
        onMouseDown={(event) => event.stopPropagation()}
        onKeyDown={onDialogKeyDown}
      >
        <div className="atelier-palette__search">
          <Search size={16} aria-hidden="true" />
          <input
            ref={inputRef}
            role="searchbox"
            aria-controls={listId}
            aria-activedescendant={activeActionId ? `${listId}-option-${activeActionId}` : undefined}
            aria-label="Search commands"
            placeholder="Search commands…"
            value={query}
            onChange={(event) => setQuery(event.target.value)}
          />
          <button type="button" className="atelier-icon-button" onClick={close} aria-label="Close command palette">
            <X size={16} aria-hidden="true" />
          </button>
        </div>
        <div id={listId} className="atelier-palette__results" role="listbox" aria-label="Commands">
          {visibleActions.length ? visibleActions.map((action) => (
            <button
              key={action.id}
              id={`${listId}-option-${action.id}`}
              type="button"
              role="option"
              aria-disabled={action.disabled || undefined}
              aria-selected={action.id === activeActionId}
              tabIndex={action.disabled ? -1 : undefined}
              className="atelier-palette__action"
              onFocus={() => setActiveActionId(action.id)}
              onMouseMove={() => setActiveActionId(action.id)}
              onClick={() => invoke(action)}
            >
              <span className="atelier-palette__action-copy">
                <span>{action.label}</span>
                {action.disabledReason ? <small>{action.disabledReason}</small> : null}
              </span>
              {action.shortcut ? <kbd>{action.shortcut}</kbd> : null}
            </button>
          )) : <p className="atelier-palette__empty">No commands match “{query}”.</p>}
        </div>
      </section>
    </div>
  );
}
