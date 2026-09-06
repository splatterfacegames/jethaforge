import type { PreferenceAdapter } from "../settings";
import { normalizeLayout, type DockLayout } from "./model";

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
/** A one-shot reveal/focus request. Change requestId to activate the same panel again. */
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
  /** Activates a registered, currently owned panel without changing its placement.
   * Requests wait for saved-layout loading; unowned/unknown targets are discarded.
   * An unchanged request does not override subsequent user tab selection.
   */
  panelActivation?: DockPanelActivationRequest;
}
export interface DockLayoutLibrary { current: DockLayout; selected: string; layouts: Record<string, DockLayout>; }
export function layoutPreferenceNamespace(registration: DockingRegistration): string {
  const scope = registration.windowHost?.persistenceScope;
  return `${registration.appId}:layouts:${encodeURIComponent(registration.workspaceId ?? scope?.workspaceId ?? "default")}:${encodeURIComponent(registration.windowId ?? scope?.windowId ?? "main")}`;
}
export async function loadLayoutLibrary(registration: DockingRegistration, panels: readonly string[], fallback: DockLayout): Promise<{ library: DockLayoutLibrary; error?: Error }> {
  const empty = { current: fallback, selected: "", layouts: {} };
  if (!registration.preferenceAdapter) return { library: empty };
  try {
    const read = await registration.preferenceAdapter.read(layoutPreferenceNamespace(registration), registration.version ?? 1);
    if (read.error) return { library: empty, error: read.error };
    if (read.values.library === undefined) return { library: empty };
    if (typeof read.values.library !== "string") throw new Error("Saved layouts have an invalid format.");
    const data: unknown = JSON.parse(read.values.library);
    if (!data || typeof data !== "object" || (data as { version?: number }).version !== 1) throw new Error("Saved layouts have an unsupported version.");
    const stored = data as { current?: unknown; selected?: unknown; layouts?: unknown };
    const layouts: Record<string, DockLayout> = Object.create(null);
    if (stored.layouts && typeof stored.layouts === "object" && !Array.isArray(stored.layouts)) {
      for (const [name, layout] of Object.entries(stored.layouts).slice(0, 100)) if (name.trim() && name.length <= 80 && name !== "__proto__" && name !== "constructor" && name !== "prototype") layouts[name] = normalizeLayout(layout, panels, fallback);
    }
    return { library: { current: normalizeLayout(stored.current, panels, fallback), selected: typeof stored.selected === "string" && Object.hasOwn(layouts, stored.selected) ? stored.selected : "", layouts } };
  } catch (error) { return { library: empty, error: error instanceof Error ? error : new Error("Could not load layouts.") }; }
}
export async function saveLayoutLibrary(registration: DockingRegistration, library: DockLayoutLibrary) {
  if (!registration.preferenceAdapter) return { ok: true };
  try { return await registration.preferenceAdapter.write(layoutPreferenceNamespace(registration), registration.version ?? 1, { library: JSON.stringify({ version: 1, ...library }) }); }
  catch (error) { return { ok: false, error: error instanceof Error ? error : new Error("Could not save layouts.") }; }
}
