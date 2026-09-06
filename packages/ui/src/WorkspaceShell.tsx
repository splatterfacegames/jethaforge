import { Box, Search, Settings2 } from "lucide-react";
import { type ReactNode, useCallback, useEffect, useMemo, useRef, useState } from "react";
import { CommandPalette, type ActionPresentation } from "./CommandPalette";
import { MenuBar, type MenuDefinition } from "./MenuBar";
import { DockWorkspace, type DockPanel } from "./docking/DockWorkspace";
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
  status?: ReactNode;
  /** General registrations replace the six legacy named slots when supplied. */
  panels?: readonly DockPanel[];
  docking?: DockingRegistration;
  onDockLayoutChange?: (layout: DockLayout) => void;
  initialLayout?: Partial<WorkspaceLayout>;
  onLayoutChange?: (layout: WorkspaceLayout) => void;
}

const defaultLayout: WorkspaceLayout = { libraryWidth: 238, rightDockWidth: 280, bottomHeight: 154 };
const dockLimits = {
  libraryWidth: [176, 420],
  rightDockWidth: [220, 440],
  bottomHeight: [92, 360],
} as const;

function clampDock(name: keyof WorkspaceLayout, value: number) {
  const [minimum, maximum] = dockLimits[name];
  return Math.min(maximum, Math.max(minimum, Math.round(Number.isFinite(value) ? value : defaultLayout[name])));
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
  onDockLayoutChange,
}: WorkspaceShellProps) {
  const [layout, setLayout] = useState<WorkspaceLayout>(() => restoredLayout(initialLayout));
  const [paletteOpen, setPaletteOpen] = useState(false);
  const [uncontrolledSettingsOpen, setUncontrolledSettingsOpen] = useState(false);

  const composing = useRef(false);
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
      if (event.isComposing || composing.current || event.key.toLocaleLowerCase() !== "k" || !(event.ctrlKey || event.metaKey)) return;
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
    <main className="atelier-shell atelier-shell--docking" data-theme={theme}>
      <style>{tokenCssText}</style>
      <header className="atelier-header">
        <div className="atelier-brand"><Box size={17} aria-hidden="true" /><span>{title}</span></div>
        {menus.length ? <MenuBar menus={menus} actions={effectiveActions} /> : null}
        <Toolbar label="Application tools" className="atelier-header__tools">
          {headerTools}
          <button type="button" className="atelier-command-trigger" onClick={() => setPaletteOpen(true)} aria-label="Search commands"><Search size={15} aria-hidden="true" /><span>Search commands</span><kbd>⌘K</kbd></button>
          {settings ? <button type="button" className="atelier-icon-button" onClick={() => setSettingsOpen(true)} aria-label="Workspace settings"><Settings2 size={16} aria-hidden="true" /></button> : null}
        </Toolbar>
      </header>
      <DockWorkspace panels={registeredPanels} defaultLayout={dockDefault} registration={docking} actions={effectiveActions} menus={menus} onLayoutChange={dockChanged} />
      {status ? <footer className="atelier-status">{status}</footer> : <footer className="atelier-status" aria-label="Application status" />}
      <CommandPalette actions={effectiveActions} open={paletteOpen} onOpenChange={setPaletteOpen} />
      {settings ? <SettingsScreen registration={settings} open={activeSettingsOpen} onOpenChange={setSettingsOpen} /> : null}
    </main>
  );
}
