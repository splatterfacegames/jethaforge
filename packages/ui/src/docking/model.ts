/** Layout preferences contain panel IDs and geometry only; never document state. */
export interface DockTabs { kind: "tabs"; id: string; panels: string[]; active: string; }
export interface DockSplit { kind: "split"; id: string; axis: "horizontal" | "vertical"; ratio: number; first: DockNode; second: DockNode; }
export type DockNode = DockTabs | DockSplit;
export interface DockRect { x: number; y: number; width: number; height: number; }
export interface DockFloat extends DockRect { group: DockTabs; }
export interface DockLayout { version: 1; root: DockNode | null; floating: DockFloat[]; }
export type DockPlacement = "center" | "left" | "right" | "top" | "bottom" | "float";
export interface PanelMinimum { id: string; minWidth?: number; minHeight?: number; }
export interface DockPanelGeometry extends DockRect { group: DockTabs; visible: boolean; floating: boolean; zIndex: number; }
export interface DockSeparator extends DockRect { node: DockSplit; span: number; minRatio: number; maxRatio: number; }
export interface DockGeometry { width: number; height: number; panels: Record<string, DockPanelGeometry>; groups: (DockRect & { group: DockTabs; floating: boolean })[]; separators: DockSeparator[]; }
export const DOCK_GAP = 6;
const finite = (value: number, fallback: number) => Number.isFinite(value) ? value : fallback;
const clamp = (value: number, min: number, max: number) => Math.max(min, Math.min(max, value));
let nextId = 0;
const id = () => `dock-${Date.now().toString(36)}-${++nextId}`;
export const tabs = (panels: string[], nodeId = id()): DockTabs => ({ kind: "tabs", id: nodeId, panels, active: panels[0] ?? "" });
export function panelIds(layout: DockLayout): string[] {
  const walk = (node: DockNode | null): string[] => !node ? [] : node.kind === "tabs" ? node.panels : [...walk(node.first), ...walk(node.second)];
  return [...walk(layout.root), ...layout.floating.flatMap((item) => item.group.panels)];
}
function mapNode(node: DockNode | null, visit: (node: DockNode) => DockNode | null): DockNode | null {
  if (!node) return null;
  if (node.kind === "tabs") return visit(node);
  const first = mapNode(node.first, visit), second = mapNode(node.second, visit);
  if (!first) return second;
  if (!second) return first;
  return visit({ ...node, first, second });
}
function mapLayout(layout: DockLayout, visit: (node: DockNode) => DockNode | null): DockLayout {
  return { ...layout, root: mapNode(layout.root, visit), floating: layout.floating.flatMap((window) => {
    const group = visit(window.group);
    return group?.kind === "tabs" ? [{ ...window, group }] : [];
  }) };
}
export function removePanel(layout: DockLayout, panelId: string): DockLayout {
  return mapLayout(layout, (node) => {
    if (node.kind !== "tabs" || !node.panels.includes(panelId)) return node;
    const panels = node.panels.filter((entry) => entry !== panelId);
    return panels.length ? { ...node, panels, active: node.active === panelId ? panels[0] : node.active } : null;
  });
}
export function activatePanel(layout: DockLayout, panelId: string): DockLayout {
  return mapLayout(layout, (node) => node.kind === "tabs" && node.panels.includes(panelId) ? { ...node, active: panelId } : node);
}
export function movePanel(layout: DockLayout, panelId: string, targetId: string | null, placement: DockPlacement, rectangle?: DockRect): DockLayout {
  if (targetId === panelId || !panelIds(layout).includes(panelId)) return layout;
  if (placement !== "float" && targetId && !panelIds(layout).includes(targetId)) return layout;
  const result = removePanel(layout, panelId);
  const group = tabs([panelId]);
  if (placement === "float") return { ...result, floating: [...result.floating, { x: 60, y: 60, width: 420, height: 300, ...rectangle, group }] };
  if (!targetId) return { ...result, root: result.root ? { kind: "split", id: id(), axis: "horizontal", ratio: .65, first: result.root, second: group } : group };
  const targetFloating = result.floating.find((window) => window.group.panels.includes(targetId));
  // Floating subwindows are tab groups; edge docking beside one joins the main tree.
  if (targetFloating && placement !== "center") return movePanel(layout, panelId, null, placement);
  return mapLayout(result, (node) => {
    if (node.kind !== "tabs" || !node.panels.includes(targetId)) return node;
    if (placement === "center") return { ...node, panels: [...node.panels, panelId], active: panelId };
    const before = placement === "left" || placement === "top";
    return { kind: "split", id: id(), axis: placement === "left" || placement === "right" ? "horizontal" : "vertical", ratio: .5, first: before ? group : node, second: before ? node : group };
  });
}
export function swapPanels(layout: DockLayout, first: string, second: string): DockLayout {
  if (!panelIds(layout).includes(first) || !panelIds(layout).includes(second)) return layout;
  const replace = (value: string) => value === first ? second : value === second ? first : value;
  return mapLayout(layout, (node) => node.kind === "tabs" ? { ...node, panels: node.panels.map(replace), active: replace(node.active) } : node);
}
export function resizeSplit(layout: DockLayout, splitId: string, ratio: number): DockLayout {
  return mapLayout(layout, (node) => node.kind === "split" && node.id === splitId ? { ...node, ratio: clamp(finite(ratio, .5), .01, .99) } : node);
}
export function updateFloat(layout: DockLayout, groupId: string, rect: DockRect): DockLayout {
  return { ...layout, floating: layout.floating.map((window) => window.group.id === groupId ? { ...window, ...rect } : window) };
}
export function clampRect(rect: DockRect, bounds: { width: number; height: number }, minimum = { width: 180, height: 100 }): DockRect {
  const maxWidth = Math.max(1, finite(bounds.width, 800)), maxHeight = Math.max(1, finite(bounds.height, 600));
  const width = clamp(finite(rect.width, 360), Math.min(minimum.width, maxWidth), maxWidth);
  const height = clamp(finite(rect.height, 240), Math.min(minimum.height, maxHeight), maxHeight);
  return { x: clamp(finite(rect.x, 0), 0, maxWidth - width), y: clamp(finite(rect.y, 0), 0, maxHeight - height), width, height };
}
/** Strict structure validation, bounded traversal, missing-registration pruning and new-panel recovery. */
export function normalizeLayout(input: unknown, registered: readonly string[], fallback?: DockLayout): DockLayout {
  const allowed = new Set(registered);
  const parse = (value: unknown): DockLayout => {
    const seen = new Set<object>(), nodeIds = new Set<string>(), panels = new Set<string>();
    let count = 0;
    const walk = (value: unknown, depth = 0): DockNode | null => {
      if (value === null) return null;
      if (typeof value !== "object" || !value || seen.has(value) || depth > 40 || ++count > 1000) throw new Error("Invalid layout tree");
      seen.add(value);
      const node = value as Record<string, unknown>;
      if (typeof node.id !== "string" || !node.id || nodeIds.has(node.id)) throw new Error("Duplicate layout node");
      nodeIds.add(node.id);
      if (node.kind === "tabs") {
        if (!Array.isArray(node.panels) || node.panels.length > 500) throw new Error("Invalid panel list");
        const ids = node.panels.filter((entry): entry is string => {
          if (typeof entry !== "string" || panels.has(entry)) throw new Error("Duplicate panel");
          panels.add(entry); return allowed.has(entry);
        });
        return ids.length ? { kind: "tabs", id: node.id, panels: ids, active: typeof node.active === "string" && ids.includes(node.active) ? node.active : ids[0] } : null;
      }
      if (node.kind !== "split" || (node.axis !== "horizontal" && node.axis !== "vertical") || typeof node.ratio !== "number" || !Number.isFinite(node.ratio)) throw new Error("Invalid split");
      const first = walk(node.first, depth + 1), second = walk(node.second, depth + 1);
      return !first ? second : !second ? first : { kind: "split", id: node.id, axis: node.axis, ratio: clamp(node.ratio, .01, .99), first, second };
    };
    if (typeof value !== "object" || !value) throw new Error("Invalid layout");
    const layout = value as Record<string, unknown>;
    if (layout.version !== 1 || !Array.isArray(layout.floating) || layout.floating.length > 100) throw new Error("Invalid layout version");
    let root = walk(layout.root);
    const floating: DockFloat[] = layout.floating.flatMap((value) => {
      if (typeof value !== "object" || !value) throw new Error("Invalid subwindow");
      const window = value as Record<string, unknown>;
      const group = walk(window.group);
      if (!group) return [];
      if (group.kind !== "tabs") throw new Error("Invalid floating group");
      if (![window.x, window.y, window.width, window.height].every((value) => typeof value === "number" && Number.isFinite(value))) throw new Error("Invalid window rectangle");
      return [{ group, ...clampRect(window as unknown as DockRect, { width: 16384, height: 16384 }) }];
    });
    const missing = [...allowed].filter((entry) => !panels.has(entry));
    if (missing.length) {
      if (!root) root = tabs(missing);
      else { let added = false; root = mapNode(root, (node) => {
        if (node.kind === "tabs" && !added) { added = true; return { ...node, panels: [...node.panels, ...missing] }; }
        return node;
      }); }
    }
    return { version: 1, root, floating };
  };
  try { return parse(input); } catch {
    try { if (fallback) return parse(fallback); } catch { /* A malformed fallback also degrades to registered tabs. */ }
    return { version: 1, root: registered.length ? tabs([...allowed], "default-tabs") : null, floating: [] };
  }
}
export function computeGeometry(layout: DockLayout, registrations: readonly PanelMinimum[], bounds: { width: number; height: number }): DockGeometry {
  const registry = new Map(registrations.map((panel) => [panel.id, panel]));
  const minimum = (node: DockNode | null): { width: number; height: number } => {
    if (!node) return { width: 0, height: 0 };
    if (node.kind === "tabs") return { width: Math.max(80, ...node.panels.map((id) => finite(registry.get(id)?.minWidth ?? 180, 180))), height: Math.max(60, ...node.panels.map((id) => finite(registry.get(id)?.minHeight ?? 100, 100))) };
    const a = minimum(node.first), b = minimum(node.second);
    return node.axis === "horizontal" ? { width: a.width + b.width + DOCK_GAP, height: Math.max(a.height, b.height) } : { width: Math.max(a.width, b.width), height: a.height + b.height + DOCK_GAP };
  };
  const min = minimum(layout.root);
  const result: DockGeometry = { width: Math.max(bounds.width, min.width), height: Math.max(bounds.height, min.height), panels: Object.create(null), groups: [], separators: [] };
  const place = (node: DockNode, rect: DockRect, floating = false, zIndex = 1) => {
    if (node.kind === "tabs") {
      result.groups.push({ ...rect, group: node, floating });
      for (const panel of node.panels) result.panels[panel] = { ...rect, group: node, visible: node.active === panel, floating, zIndex };
      return;
    }
    const horizontal = node.axis === "horizontal";
    const span = (horizontal ? rect.width : rect.height) - DOCK_GAP;
    const a = minimum(node.first), b = minimum(node.second);
    const minRatio = (horizontal ? a.width : a.height) / span, maxRatio = 1 - (horizontal ? b.width : b.height) / span;
    const size = clamp(span * node.ratio, span * minRatio, span * maxRatio);
    place(node.first, { ...rect, ...(horizontal ? { width: size } : { height: size }) }, floating, zIndex);
    result.separators.push({ ...rect, ...(horizontal ? { x: rect.x + size, width: DOCK_GAP } : { y: rect.y + size, height: DOCK_GAP }), node, span, minRatio, maxRatio });
    place(node.second, { ...rect, ...(horizontal ? { x: rect.x + size + DOCK_GAP, width: span - size } : { y: rect.y + size + DOCK_GAP, height: span - size }) }, floating, zIndex);
  };
  if (layout.root) place(layout.root, { x: 0, y: 0, width: result.width, height: result.height });
  layout.floating.forEach((window, index) => place(window.group, clampRect(window, bounds, minimum(window.group)), true, index + 10));
  return result;
}
export function createNamedSlotLayout(widths = { libraryWidth: 238, rightDockWidth: 280, bottomHeight: 154 }): DockLayout {
  const split = (id: string, axis: DockSplit["axis"], ratio: number, first: DockNode, second: DockNode): DockSplit => ({ kind: "split", id, axis, ratio, first, second });
  return { version: 1, root: split("bottom-split", "vertical", 1 - widths.bottomHeight / 900,
    split("library-split", "horizontal", widths.libraryWidth / 1440, tabs(["library"], "library-tabs"),
      split("properties-split", "horizontal", 1 - widths.rightDockWidth / 1000,
        split("views-split", "horizontal", .5, tabs(["view-3d"], "view-3d-tabs"), tabs(["view-2d"], "view-2d-tabs")),
        split("inspector-split", "vertical", .38, tabs(["objects"], "objects-tabs"), tabs(["inspector"], "inspector-tabs")))), tabs(["bottom"], "bottom-tabs")), floating: [] };
}
