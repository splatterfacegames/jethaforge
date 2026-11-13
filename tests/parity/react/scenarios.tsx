// React side of the parity scenarios; ids match ../scenarios.json and
// ../slint-render/ui/harness.slint.
import { useEffect, type ComponentType } from "react";
import { Search, Settings2, Box, X } from "lucide-react";
import { Button, ButtonGroup, Checkbox, Input, Panel, Select, Switch, Textarea, Toolbar } from "../../../packages/ui/src/index";
import { CommandPalette, type ActionPresentation } from "../../../packages/ui/src/CommandPalette";
import { ContextMenu } from "../../../packages/ui/src/ContextMenu";
import { MenuBar, type MenuDefinition } from "../../../packages/ui/src/MenuBar";
import { ConfirmModal, Modal } from "../../../packages/ui/src/Modal";
import { SettingsScreen } from "../../../packages/ui/src/SettingsScreen";
import { createMemoryPreferenceAdapter, type SettingsRegistration } from "../../../packages/ui/src/settings";
import { ToastProvider, toast } from "../../../packages/ui/src/Toast";
import { WorkspaceShell } from "../../../packages/ui/src/WorkspaceShell";

export const scenarios: Record<string, ComponentType> = {
  panel: () => (
    <Panel id="objects" title="Objects" toolbar={<Toolbar label="Panel tools"><button type="button">Fit</button></Toolbar>}>
      <div>Body content</div>
    </Panel>
  ),
  "panel-scroll": () => (
    <Panel id="layers" title="Layers">
      {Array.from({ length: 12 }, (_, i) => <div key={i}>Layer {i + 1}</div>)}
    </Panel>
  ),
  toolbar: () => (
    <div style={{ padding: 8 }}>
      <Toolbar label="Viewport tools">
        <button type="button">Fit all</button>
        <button type="button">Frame</button>
        <button type="button" disabled>Reset</button>
      </Toolbar>
    </div>
  ),
  "icon-buttons": () => (
    <div style={{ display: "flex", gap: 4, padding: "6px 8px" }}>
      <button type="button" className="atelier-icon-button" aria-label="Search commands"><Search size={16} aria-hidden="true" /></button>
      <button type="button" className="atelier-icon-button" aria-label="Workspace settings"><Settings2 size={16} aria-hidden="true" /></button>
      <button type="button" className="atelier-icon-button" aria-label="Project"><Box size={17} aria-hidden="true" /></button>
    </div>
  ),
};

// Typography probe: "HH" cells at integer tops, line-height 1.35, for measuring
// where each toolkit puts cap tops and baselines. Sizes x weights.
export const typographySizes = [10, 11, 12, 13, 14, 16, 18, 20] as const;
export const typographyWeights = [400, 650, 600, 500] as const;
scenarios.typography = () => (
  <>
    {typographySizes.flatMap((size, row) => typographyWeights.map((weight, column) => (
      <div key={`${size}-${weight}`} style={{ position: "absolute", left: 4 + column * 64, top: 4 + row * 30, fontSize: size, fontWeight: weight, lineHeight: 1.35 }}>HH</div>
    )))}
  </>
);

const row = { display: "flex", gap: 8, alignItems: "center", flexWrap: "wrap" } as const;
scenarios.buttons = () => (
  <div style={{ padding: 12, display: "grid", gap: 10 }}>
    <div style={row}>
      <Button>Primary</Button>
      <Button variant="secondary">Secondary</Button>
      <Button variant="outline">Outline</Button>
      <Button variant="ghost">Ghost</Button>
      <Button variant="danger">Danger</Button>
      <Button variant="success">Success</Button>
    </div>
    <div style={row}>
      <Button size="xs">Extra small</Button>
      <Button size="sm">Small</Button>
      <Button size="lg">Large</Button>
      <Button size="xl">Extra large</Button>
    </div>
    <div style={row}>
      <Button leftIcon={<Search />}>Search</Button>
      <Button variant="outline" rightIcon={<Settings2 />}>Settings</Button>
      <Button loading>Saving</Button>
      <Button disabled>Disabled</Button>
      <Button variant="secondary" iconOnly leftIcon={<X />}>Close</Button>
    </div>
  </div>
);
scenarios["button-group"] = () => (
  <div style={{ padding: 12 }}>
    <ButtonGroup aria-label="Alignment">
      <Button variant="outline">Left</Button>
      <Button variant="outline">Center</Button>
      <Button variant="outline">Right</Button>
    </ButtonGroup>
  </div>
);
scenarios.inputs = () => (
  <div style={{ padding: 12, display: "grid", gridTemplateColumns: "1fr 1fr", gap: 12 }}>
    <Input label="Project name" defaultValue="Atelier" helperText="Shown in the title bar." />
    <Input label="Search" placeholder="Search patterns" leftIcon={<Search />} />
    <Input label="Filled" variant="filled" defaultValue="Filled value" size="sm" />
    <Input label="Outline" variant="outline" defaultValue="Outline value" size="lg" />
    <Input label="Seam allowance" defaultValue="-1" errorMessage="Must be at least 0." />
    <Input label="Disabled" defaultValue="Read only" disabled />
  </div>
);
scenarios.textarea = () => (
  <div style={{ padding: 12 }}>
    <Textarea label="Notes" defaultValue={"Line one\nLine two"} helperText="Saved with the project." />
  </div>
);
scenarios.select = () => (
  <div style={{ padding: 12, display: "grid", gridTemplateColumns: "1fr 1fr", gap: 12 }}>
    <Select label="Fabric" options={[{ value: "cotton", label: "Cotton" }, { value: "denim", label: "Denim" }]} defaultValue="denim" />
    <Select label="Size" options={[{ value: "s", label: "Small" }, { value: "m", label: "Medium" }]} helperText="Choose a size." />
  </div>
);
scenarios.toggles = () => (
  <div style={{ padding: 12, display: "grid", gridTemplateColumns: "1fr 1fr", gap: 14 }}>
    <Checkbox label="Show grid" defaultChecked />
    <Switch label="Snap to grid" defaultChecked />
    <Checkbox label="Show seams" description="Draw seam allowances." />
    <Switch label="Autosave" description="Save every minute." />
    <Checkbox label="Locked" disabled defaultChecked />
    <Switch label="Invalid" error defaultChecked />
    <Checkbox label="Mixed" indeterminate />
    <Checkbox label="Required" error />
  </div>
);

// Dialogs, menus and the shell chrome. The sample actions, menus and settings
// match ../slint-render/src/main.rs.
const noop = () => {};
export const sampleActions: ActionPresentation[] = [
  { id: "file.new", label: "New project", shortcut: "Ctrl N", onInvoke: noop },
  { id: "file.open", label: "Open…", shortcut: "Ctrl O", onInvoke: noop },
  { id: "file.export", label: "Export SVG", aliases: ["vector"], onInvoke: noop },
  { id: "file.print", label: "Print", disabled: true, disabledReason: "No printer connected", onInvoke: noop },
  { id: "edit.undo", label: "Undo", shortcut: "Ctrl Z", onInvoke: noop },
  { id: "view.grid", label: "Toggle grid", shortcut: "G", onInvoke: noop },
];
export const sampleMenus: MenuDefinition[] = [
  { id: "file", label: "File", items: [
    { id: "file.new", actionId: "file.new" },
    { id: "file.open", actionId: "file.open" },
    { id: "recent", kind: "submenu", label: "Open recent", items: [{ id: "file.open", actionId: "file.open" }] },
    { id: "sep", kind: "separator" },
    { id: "file.export", actionId: "file.export" },
    { id: "file.print", actionId: "file.print" },
  ] },
  { id: "edit", label: "Edit", items: [{ id: "edit.undo", actionId: "edit.undo" }] },
  { id: "view", label: "View", items: [{ id: "view.grid", actionId: "view.grid" }] },
];

// WorkspaceShell's header markup (WorkspaceShell.tsx), without the docking body.
function Header({ openFirstMenu = false }: { openFirstMenu?: boolean }) {
  useEffect(() => {
    if (openFirstMenu) document.querySelector<HTMLButtonElement>('.atelier-menu-bar [aria-haspopup="menu"]')?.click();
  }, [openFirstMenu]);
  return (
    <header className="atelier-header">
      <div className="atelier-brand"><Box size={17} aria-hidden="true" /><span className="atelier-brand__title">Atelier</span></div>
      <MenuBar menus={sampleMenus} actions={sampleActions} />
      <Toolbar label="Application tools" className="atelier-header__tools">
        <button type="button" className="atelier-command-trigger" aria-label="Search commands"><Search size={15} aria-hidden="true" /><span>Search commands</span><kbd>Ctrl K</kbd></button>
        <button type="button" className="atelier-icon-button" aria-label="Workspace settings"><Settings2 size={16} aria-hidden="true" /></button>
      </Toolbar>
    </header>
  );
}
scenarios.header = () => <Header />;
scenarios["menu-open"] = () => <Header openFirstMenu />;
scenarios["status-bar"] = () => (
  <footer className="atelier-status" aria-label="Application status" style={{ height: 24 }}>
    {["Ready", "3 objects", "Zoom 100%"].map((item) => <span className="atelier-status__item" key={item}>{item}</span>)}
  </footer>
);
scenarios["context-menu"] = () => (
  <ContextMenu position={{ x: 24, y: 20 }} onClose={noop} actions={sampleActions} items={[
    { id: "file.new", actionId: "file.new" },
    { id: "file.open", actionId: "file.open" },
    { id: "sep", kind: "separator" },
    { id: "file.export", actionId: "file.export" },
    { id: "file.print", actionId: "file.print" },
  ]} />
);
scenarios.modal = () => (
  <Modal isOpen onClose={noop} title="Export" footer={<>
    <button type="button" className="atelier-dialog-button">Cancel</button>
    <button type="button" className="atelier-dialog-button atelier-dialog-button--confirm">Export</button>
  </>}>
    <div className="atelier-modal__message">Export the selection as an SVG file.</div>
  </Modal>
);
scenarios.confirm = () => (
  <ConfirmModal isOpen onClose={noop} onConfirm={noop} title="Delete layer" message="This cannot be undone." confirmText="Delete" variant="danger" />
);
function Toasts() {
  useEffect(() => {
    // Child effects run before ToastProvider registers itself; wait a tick.
    const timer = setTimeout(() => {
    toast.success("Project saved to disk.", { title: "Saved", duration: 0 });
    toast.error("The export could not be written.", { duration: 0, action: { label: "Retry", onClick: noop } });
    toast.info("Autosave is on.", { duration: 0, dismissible: false });
    });
    return () => clearTimeout(timer);
  }, []);
  return null;
}
scenarios.toasts = () => <ToastProvider><Toasts /></ToastProvider>;
scenarios.palette = () => <CommandPalette actions={sampleActions} open onOpenChange={noop} />;
export const sampleSettings: SettingsRegistration = {
  appId: "parity",
  version: 1,
  preferenceAdapter: createMemoryPreferenceAdapter(),
  categories: [
    { id: "general", label: "General", fields: [
      { id: "theme", label: "Theme", type: "enum", scope: "device", defaultValue: "light", choices: [{ value: "light", label: "Light" }, { value: "dark", label: "Dark" }] },
      { id: "autosave", label: "Autosave", type: "boolean", scope: "operator", defaultValue: true, description: "Save while you work." },
    ] },
    { id: "editor", label: "Editor", description: "Applies to every project.", fields: [
      { id: "grid", label: "Grid size", type: "number", scope: "device", defaultValue: 10, min: 1, max: 100, description: "Millimetres between grid lines." },
      { id: "units", label: "Units label", type: "text", scope: "device", defaultValue: "", placeholder: "mm" },
    ] },
  ],
};
scenarios.settings = () => <SettingsScreen registration={sampleSettings} open onOpenChange={noop} />;

// The docking workspace: WorkspaceShell with its six named slots and default
// layout. Matches the DockScenario in ../slint-render/ui/harness.slint.
scenarios.docking = () => (
  <WorkspaceShell
    theme={new URLSearchParams(location.search).get("theme") === "dark" ? "dark" : "light"}
    title="Atelier"
    actions={sampleActions}
    menus={sampleMenus}
    library={<div>Library items</div>}
    view3d={<div />}
    view2d={<div />}
    objects={<div>3 objects</div>}
    inspector={<div>Nothing selected</div>}
    bottom={<div>No activity</div>}
    status={<>Ready</>}
  />
);
