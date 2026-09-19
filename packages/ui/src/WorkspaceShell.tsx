import { Box, Search, Settings2 } from "lucide-react";
import { Children, Fragment, isValidElement, type ReactNode, useCallback, useEffect, useMemo, useRef, useState } from "react";
import { CommandPalette, type ActionPresentation } from "./CommandPalette";
import { MenuBar, type MenuDefinition } from "./MenuBar";
import { DockWorkspace, type DockCommand, type DockCommandResult, type DockPanel } from "./docking/DockWorkspace";
import { createNamedSlotLayout, type DockLayout, type DockNode } from "./docking/model";
import type { DockingRegistration } from "./docking/persistence";
import { SettingsScreen } from "./SettingsScreen";
import type { SettingsRegistration } from "./settings";
import { Toolbar } from "./Toolbar";
import { tokenCssText, type ThemeName } from "./tokens";

export interface WorkspaceLayout {
  libraryWidth: number;
  rightDockWidth: number;
  bottomHeight: number;
}

export interface WorkspaceShellProps {
  library?: ReactNode;
  view3d?: ReactNode;
  view2d?: ReactNode;
  objects?: ReactNode;
  inspector?: ReactNode;
  bottom?: ReactNode;
  /** Presentation-only action catalog. Application callbacks supply behavior. */
  actions: readonly ActionPresentation[];
  title?: string;
  theme?: ThemeName;
  /** CSP nonce supplied by the host for the generated token stylesheet. */
  nonce?: string;
  /** App-defined menus that resolve their action IDs through `actions`. */
  menus?: readonly MenuDefinition[];
  /** Enables the shared settings screen and its palette action. */
  settings?: SettingsRegistration;
  settingsAction?: Omit<ActionPresentation, "onInvoke" | "disabled" | "disabledReason">;
  settingsOpen?: boolean;
  onSettingsOpenChange?: (open: boolean) => void;
  panelLabels?: Partial<{ library: string; objects: string; inspector: string; bottom: string }>;
  viewLabels?: Partial<{ primary: string; secondary: string }>;
  viewToolbars?: Partial<{ primary: ReactNode; secondary: ReactNode }>;
  headerTools?: ReactNode;
  /** Each top-level child becomes one status item; the shell spaces items and draws a separator between them. A single string or node is one item. */
  status?: ReactNode;
  /** General registrations replace the six legacy named slots when supplied. */
  panels?: readonly DockPanel[];
  docking?: DockingRegistration;
  /** Shows the docking onboarding hint in the layout bar. Default true. */
  dockingHints?: boolean;
  onDockLayoutChange?: (layout: DockLayout) => void;
  dockCommand?: DockCommand;
  onDockCommandResult?: (result: DockCommandResult) => void;
  initialLayout?: Partial<WorkspaceLayout>;
  onLayoutChange?: (layout: WorkspaceLayout) => void;
}

const defaultLayout: WorkspaceLayout = { libraryWidth: 238, rightDockWidth: 280, bottomHeight: 154 };

type NavigatorWithUserAgentData = Navigator & {
  readonly userAgentData?: { readonly platform?: string };
};

function commandShortcutHint() {
  if (typeof navigator === "undefined") return "Ctrl K";
  const platform = (navigator as NavigatorWithUserAgentData).userAgentData?.platform || navigator.platform;
  return /Mac|iPhone|iPad|iPod/i.test(platform) ? "⌘K" : "Ctrl K";
}

function hasOpenDialog() {
  return Array.from(document.querySelectorAll<HTMLElement>('[role="dialog"], [role="alertdialog"], dialog[open]'))
    .some((dialog) => {
      if (dialog.closest('[hidden], [inert], [aria-hidden="true"]')) return false;
      for (let element: HTMLElement | null = dialog; element; element = element.parentElement) {
        const style = getComputedStyle(element);
        if (style.display === "none" || style.visibility === "hidden" || style.visibility === "collapse") return false;
      }
      return true;
    });
}
const dockLimits = {
  libraryWidth: [176, 420],
  rightDockWidth: [220, 440],
  bottomHeight: [92, 360],
} as const;

function clampDock(name: keyof WorkspaceLayout, value: number) {
  const [minimum, maximum] = dockLimits[name];
  return Math.min(maximum, Math.max(minimum, Math.round(Number.isFinite(value) ? value : defaultLayout[name])));
}

// Fragments render no node of their own, so their children count as sibling status items.
function flattenStatusItems(status: ReactNode): ReactNode[] {
  return Children.toArray(status).flatMap((child) =>
    isValidElement(child) && child.type === Fragment
      ? flattenStatusItems((child.props as { children?: ReactNode }).children)
      : [child],
  );
}

function restoredLayout(initialLayout?: Partial<WorkspaceLayout>): WorkspaceLayout {
  const requested = { ...defaultLayout, ...initialLayout };
  return {
    libraryWidth: clampDock("libraryWidth", requested.libraryWidth),
    rightDockWidth: clampDock("rightDockWidth", requested.rightDockWidth),
    bottomHeight: clampDock("bottomHeight", requested.bottomHeight),
  };
}

export function WorkspaceShell({
  library,
  view3d,
  view2d,
  objects,
  inspector,
  bottom,
  actions,
  title = "Workspace",
  theme = "light",
  nonce,
  menus = [],
  settings,
  settingsAction,
  settingsOpen,
  onSettingsOpenChange,
  panelLabels,
  viewLabels,
  viewToolbars,
  headerTools,
  status,
  initialLayout,
  onLayoutChange,
  panels,
  docking,
  dockingHints = true,
  onDockLayoutChange,
  dockCommand,
  onDockCommandResult,
}: WorkspaceShellProps) {
  const [layout, setLayout] = useState<WorkspaceLayout>(() => restoredLayout(initialLayout));
  const [paletteOpen, setPaletteOpen] = useState(false);
  const [uncontrolledSettingsOpen, setUncontrolledSettingsOpen] = useState(false);

  const composing = useRef(false);
  const shellRef = useRef<HTMLElement>(null);
  const activeSettingsOpen = settingsOpen ?? uncontrolledSettingsOpen;
  const setSettingsOpen = useCallback((open: boolean) => {
    if (settingsOpen === undefined) setUncontrolledSettingsOpen(open);
    onSettingsOpenChange?.(open);
  }, [onSettingsOpenChange, settingsOpen]);

  useEffect(() => {
    onLayoutChange?.(layout);
  }, [layout, onLayoutChange]);

  useEffect(() => {
    const start = () => { composing.current = true; };
    const end = () => { composing.current = false; };
    const shortcut = (event: KeyboardEvent) => {
      if (event.defaultPrevented || event.isComposing || composing.current || event.keyCode === 229
        || event.altKey || event.shiftKey || event.ctrlKey === event.metaKey
        || event.key.toLocaleLowerCase() !== "k") return;
      const targetShell = event.target instanceof Element ? event.target.closest(".atelier-shell") : null;
      const activeShell = document.activeElement?.closest(".atelier-shell");
      const shortcutShell = targetShell ?? activeShell ?? document.querySelector(".atelier-shell");
      if (shortcutShell !== shellRef.current || hasOpenDialog()) return;
      event.preventDefault();
      setPaletteOpen(true);
    };
    document.addEventListener("compositionstart", start);
    document.addEventListener("compositionend", end);
    document.addEventListener("keydown", shortcut);
    return () => {
      document.removeEventListener("compositionstart", start);
      document.removeEventListener("compositionend", end);
      document.removeEventListener("keydown", shortcut);
    };
  }, []);

  const effectiveActions = settings ? [
    ...actions.filter((action) => action.id !== (settingsAction?.id ?? "workspace.settings")),
    {
      id: settingsAction?.id ?? "workspace.settings",
      label: settingsAction?.label ?? "Settings",
      aliases: settingsAction?.aliases,
      shortcut: settingsAction?.shortcut,
      group: settingsAction?.group,
      onInvoke: () => setSettingsOpen(true),
    },
  ] : actions;
  const labels = {
    library: panelLabels?.library ?? "Library",
    objects: panelLabels?.objects ?? "Objects",
    inspector: panelLabels?.inspector ?? "Inspector",
    bottom: panelLabels?.bottom ?? "Activity",
    primary: viewLabels?.primary ?? "Primary view",
    secondary: viewLabels?.secondary ?? "Secondary view",
  };

  const dockDefault = useMemo(() => panels
    ? { version: 1 as const, root: panels.length ? { kind: "tabs" as const, id: "workspace-tabs", panels: panels.map((panel) => panel.id), active: panels[0].id } : null, floating: [] }
    : createNamedSlotLayout(restoredLayout(initialLayout)), [Boolean(panels)]);
  const registeredPanels: readonly DockPanel[] = panels ?? [
    { id: "library", title: labels.library, content: library, minWidth: 176 },
    { id: "view-3d", title: labels.primary, content: view3d, viewport: true, minWidth: 240, minHeight: 180, toolbar: viewToolbars?.primary },
    { id: "view-2d", title: labels.secondary, content: view2d, viewport: true, minWidth: 240, minHeight: 180, toolbar: viewToolbars?.secondary },
    { id: "objects", title: labels.objects, content: objects, minWidth: 220 },
    { id: "inspector", title: labels.inspector, content: inspector, minWidth: 220 },
    { id: "bottom", title: labels.bottom, content: bottom, minHeight: 92 },
  ];
  const dockChanged = (next: DockLayout) => {
    onDockLayoutChange?.(next);
    const legacy = { ...layout };
    const visit = (node: DockNode | null) => {
      if (!node || node.kind !== "split") return;
      if (node.id === "library-split") legacy.libraryWidth = clampDock("libraryWidth", node.ratio * 1440);
      if (node.id === "properties-split") legacy.rightDockWidth = clampDock("rightDockWidth", (1 - node.ratio) * 1000);
      if (node.id === "bottom-split") legacy.bottomHeight = clampDock("bottomHeight", (1 - node.ratio) * 900);
      visit(node.first); visit(node.second);
    };
    visit(next.root);
    setLayout(legacy);
  };
  return (
    <main ref={shellRef} className="atelier-shell atelier-shell--docking" data-theme={theme}>
      <style nonce={nonce}>{tokenCssText}</style>
      <header className="atelier-header">
        <div className="atelier-brand"><Box size={17} aria-hidden="true" /><span className="atelier-brand__title" title={title}>{title}</span></div>
        {menus.length ? <MenuBar menus={menus} actions={effectiveActions} /> : null}
        <Toolbar label="Application tools" className="atelier-header__tools">
          {headerTools}
          <button type="button" className="atelier-command-trigger" onClick={() => setPaletteOpen(true)} aria-label="Search commands"><Search size={15} aria-hidden="true" /><span>Search commands</span><kbd>{commandShortcutHint()}</kbd></button>
          {settings ? <button type="button" className="atelier-icon-button" onClick={() => setSettingsOpen(true)} aria-label="Workspace settings"><Settings2 size={16} aria-hidden="true" /></button> : null}
        </Toolbar>
      </header>
      <DockWorkspace panels={registeredPanels} defaultLayout={dockDefault} registration={docking} actions={effectiveActions} hints={dockingHints} menus={menus} onLayoutChange={dockChanged} command={dockCommand} onCommandResult={onDockCommandResult} />
      <footer className="atelier-status" aria-label="Application status">
        {flattenStatusItems(status)
          .filter((child) => typeof child !== "string" || child.trim() !== "")
          .map((child, index) => (
            <span className="atelier-status__item" key={index}>{child}</span>
          ))}
      </footer>
      <CommandPalette actions={effectiveActions} open={paletteOpen} onOpenChange={setPaletteOpen} />
      {settings ? <SettingsScreen registration={settings} open={activeSettingsOpen} onOpenChange={setSettingsOpen} /> : null}
    </main>
  );
}
