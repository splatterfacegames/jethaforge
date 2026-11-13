// React side of the parity scenarios; ids match ../scenarios.json and
// ../slint-render/ui/harness.slint.
import type { ComponentType } from "react";
import { Search, Settings2, Box, X } from "lucide-react";
import { Button, ButtonGroup, Checkbox, Input, Panel, Select, Switch, Textarea, Toolbar } from "../../../packages/ui/src/index";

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
