// React side of the parity scenarios; ids match ../scenarios.json and
// ../slint-render/ui/harness.slint.
import type { ComponentType } from "react";
import { Search, Settings2, Box } from "lucide-react";
import { Panel, Toolbar } from "../../../packages/ui/src/index";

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
export const typographyWeights = [400, 650, 600] as const;
scenarios.typography = () => (
  <>
    {typographySizes.flatMap((size, row) => typographyWeights.map((weight, column) => (
      <div key={`${size}-${weight}`} style={{ position: "absolute", left: 4 + column * 64, top: 4 + row * 30, fontSize: size, fontWeight: weight, lineHeight: 1.35 }}>HH</div>
    )))}
  </>
);
