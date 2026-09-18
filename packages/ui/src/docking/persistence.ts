import type { PreferenceAdapter, PreferenceWriteResult } from "../settings";
import { normalizeLayout, type DockLayout } from "./model";

function inspectStoredLayout(input: unknown, registered: readonly string[]): { valid: boolean; unknown: boolean } {
  const allowed = new Set(registered), seen = new Set<object>(), nodeIds = new Set<string>(), panels = new Set<string>();
  let unknown = false, count = 0;
  const walk = (value: unknown, depth = 0): void => {
    if (value === null) return;
    if (typeof value !== "object" || !value || seen.has(value) || depth > 40 || ++count > 1000) throw new Error("Invalid layout tree");
    seen.add(value);
    const node = value as Record<string, unknown>;
    if (typeof node.id !== "string" || !node.id || nodeIds.has(node.id)) throw new Error("Duplicate layout node");
    nodeIds.add(node.id);
    if (node.kind === "tabs") {
      if (!Array.isArray(node.panels) || node.panels.length > 500) throw new Error("Invalid panel list");
      for (const panel of node.panels) {
        if (typeof panel !== "string" || panels.has(panel)) throw new Error("Duplicate panel");
        panels.add(panel); unknown ||= !allowed.has(panel);
      }
      if (typeof node.active !== "string" || !node.panels.includes(node.active)) throw new Error("Invalid active panel");
      return;
    }
    if (node.kind !== "split" || (node.axis !== "horizontal" && node.axis !== "vertical") || typeof node.ratio !== "number" || !Number.isFinite(node.ratio)) throw new Error("Invalid split");
    walk(node.first, depth + 1); walk(node.second, depth + 1);
  };
  try {
    if (!input || typeof input !== "object") throw new Error("Invalid layout");
    const layout = input as Record<string, unknown>;
    if (layout.version !== 1 || !Array.isArray(layout.floating) || layout.floating.length > 100) throw new Error("Invalid layout version");
    walk(layout.root);
    for (const entry of layout.floating) {
      if (!entry || typeof entry !== "object") throw new Error("Invalid subwindow");
      const window = entry as Record<string, unknown>;
      walk(window.group);
      if (!window.group || typeof window.group !== "object" || (window.group as Record<string, unknown>).kind !== "tabs" || ![window.x, window.y, window.width, window.height].every((value) => typeof value === "number" && Number.isFinite(value))) throw new Error("Invalid subwindow");
    }
    return { valid: true, unknown };
  } catch {
    return { valid: false, unknown: false };
  }
}

export interface DockWindowHost {
  /** Authoritative current ownership, including an empty pending destination. */
  readonly ownedPanelIds?: readonly string[];
  /** Full replacement snapshots on additions AND removals. */
  subscribeOwnedPanels?(listener: (panelIds: readonly string[]) => void): () => void;
  readonly persistenceScope?: { workspaceId: string; windowId: string };
  /** Resolves only after the destination window acknowledges ownership. */
  detachPanel(panelId: string): Promise<void>;
  /** Source visibility is restored when the destination closes or returns a panel. */
  subscribeReturnedPanels?(listener: (panelIds: readonly string[]) => void): () => void;
}
/**
 * A one-shot reveal/focus request. Change requestId to activate the same panel again.
 * Requests wait for the current load generation and the first authoritative ownership
 * snapshot; a scope/generation change consumes the request without replay. When both
 * channels are pending, DockCommand takes precedence and convenience activation does
 * not steal focus.
 */
export interface DockPanelActivationRequest {
  panelId: string;
  requestId: string | number;
}
export interface DockingRegistration {
  appId: string;
  /** Stable project/workspace scope; defaults to the window host scope. */
  workspaceId?: string;
  /** Stable window scope; defaults to the window host scope, or main. */
  windowId?: string;
  version?: number;
  defaultLayout?: DockLayout;
  preferenceAdapter?: PreferenceAdapter;
  hotboxDelayMs?: number;
  windowHost?: DockWindowHost;
  /** Includes a generic recovery warning when stored layouts name unavailable panels. */
  reportUnknownPanels?: boolean;
  /** Activates a registered, currently owned panel without changing its placement.
   * Requests wait for the current saved-layout load and authoritative ownership;
   * scope/generation changes discard them without replay. Unowned/unknown targets
   * are discarded, and an unchanged request does not override later user selection.
   * A simultaneous DockCommand/reset wins without convenience focus.
   */
  panelActivation?: DockPanelActivationRequest;
}
export interface DockLayoutLibrary { current: DockLayout; selected: string; layouts: Record<string, DockLayout>; }
export function layoutPreferenceNamespace(registration: DockingRegistration): string {
  const scope = registration.windowHost?.persistenceScope;
  return `${registration.appId}:layouts:${encodeURIComponent(registration.workspaceId ?? scope?.workspaceId ?? "default")}:${encodeURIComponent(registration.windowId ?? scope?.windowId ?? "main")}`;
}
export function dockingHintsPreferenceNamespace(registration: DockingRegistration): string {
  return `${registration.appId}:docking-hints`;
}
export async function loadDockingHintsDismissed(registration: DockingRegistration): Promise<boolean> {
  if (!registration.preferenceAdapter) return false;
  try {
    const read = await registration.preferenceAdapter.read(dockingHintsPreferenceNamespace(registration), 1);
    return read.values.dismissed === true;
  } catch { return false; }
}
export async function saveDockingHintsDismissed(registration: DockingRegistration): Promise<PreferenceWriteResult> {
  if (!registration.preferenceAdapter) return { ok: true };
  try { return await registration.preferenceAdapter.write(dockingHintsPreferenceNamespace(registration), 1, { dismissed: true }); }
  catch (error) { return { ok: false, error: error instanceof Error ? error : new Error("Could not save docking hints.") }; }
}
type DockLayoutLoadContext = { panels: readonly string[]; fallback: DockLayout };
type DockLayoutLoadContextProvider = () => DockLayoutLoadContext;
const emptyLayoutLibrary = (fallback: DockLayout): DockLayoutLibrary => ({ current: fallback, selected: "", layouts: {} });

async function loadLayoutLibraryWithContext(registration: DockingRegistration, getContext: DockLayoutLoadContextProvider): Promise<{ library: DockLayoutLibrary; error?: Error }> {
  if (!registration.preferenceAdapter) return { library: emptyLayoutLibrary(getContext().fallback) };
  try {
    const read = await registration.preferenceAdapter.read(layoutPreferenceNamespace(registration), registration.version ?? 1);
    const { panels, fallback } = getContext();
    const empty = emptyLayoutLibrary(fallback);
    if (read.error) return { library: empty, error: read.error };
    if (read.values.library === undefined) return { library: empty };
    if (typeof read.values.library !== "string") throw new Error("Saved layouts have an invalid format.");
    const data: unknown = JSON.parse(read.values.library);
    if (!data || typeof data !== "object" || (data as { version?: number }).version !== 1) throw new Error("Saved layouts have an unsupported version.");
    const stored = data as { current?: unknown; selected?: unknown; layouts?: unknown };
    if (stored.current !== undefined && !inspectStoredLayout(stored.current, panels).valid) throw new Error("Saved layouts contain an invalid layout.");
    const layouts: Record<string, DockLayout> = Object.create(null);
    let unknownPanels = false;
    if (stored.layouts && typeof stored.layouts === "object" && !Array.isArray(stored.layouts)) {
      for (const [name, layout] of Object.entries(stored.layouts).slice(0, 100)) if (name.trim() && name.length <= 80 && name !== "__proto__" && name !== "constructor" && name !== "prototype") {
        const inspected = inspectStoredLayout(layout, panels);
        if (!inspected.valid) throw new Error("Saved layouts contain an invalid layout.");
        unknownPanels ||= Boolean(registration.reportUnknownPanels && inspected.unknown);
        layouts[name] = normalizeLayout(layout, panels, fallback);
      }
    }
    unknownPanels ||= Boolean(registration.reportUnknownPanels && inspectStoredLayout(stored.current, panels).unknown);
    return { library: { current: normalizeLayout(stored.current, panels, fallback), selected: typeof stored.selected === "string" && Object.hasOwn(layouts, stored.selected) ? stored.selected : "", layouts }, ...(unknownPanels ? { error: new Error("Some saved panels are unavailable and were restored to the current registration.") } : {}) };
  } catch (error) { return { library: emptyLayoutLibrary(getContext().fallback), error: error instanceof Error ? error : new Error("Could not load layouts.") }; }
}
export async function loadLayoutLibrary(registration: DockingRegistration, panels: readonly string[], fallback: DockLayout): Promise<{ library: DockLayoutLibrary; error?: Error }> {
  return loadLayoutLibraryWithContext(registration, () => ({ panels, fallback }));
}
/** Loads saved layouts with the registration context that exists when storage finishes reading. */
export async function loadLayoutLibraryWithCurrentContext(registration: DockingRegistration, getContext: DockLayoutLoadContextProvider): Promise<{ library: DockLayoutLibrary; error?: Error }> {
  return loadLayoutLibraryWithContext(registration, getContext);
}
export async function saveLayoutLibrary(registration: DockingRegistration, library: DockLayoutLibrary) {
  if (!registration.preferenceAdapter) return { ok: true };
  try { return await registration.preferenceAdapter.write(layoutPreferenceNamespace(registration), registration.version ?? 1, { library: JSON.stringify({ version: 1, ...library }) }); }
  catch (error) { return { ok: false, error: error instanceof Error ? error : new Error("Could not save layouts.") }; }
}
