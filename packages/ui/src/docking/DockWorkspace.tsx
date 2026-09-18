import { useEffect, useLayoutEffect, useMemo, useRef, useState, type CSSProperties, type PointerEvent, type ReactNode } from "react";
import type { ActionPresentation } from "../CommandPalette";
import { MenuBar, type MenuDefinition } from "../MenuBar";
import { activatePanel, clampRect, computeGeometry, movePanel, normalizeLayout, resizeSplit, swapPanels, updateFloat, type DockLayout, type DockPlacement, type DockRect, type DockSeparator } from "./model";
import { layoutPreferenceNamespace, loadDockingHintsDismissed, loadLayoutLibraryWithCurrentContext, saveDockingHintsDismissed, saveLayoutLibrary, type DockingRegistration, type DockLayoutLibrary, type DockPanelActivationRequest } from "./persistence";
import { useSpaceHotbox } from "./useSpaceHotbox";
import { PanelErrorBoundary } from "./PanelErrorBoundary";
import "./docking.css";

export interface DockPanel { id: string; title: string; content: ReactNode; viewport?: boolean; minWidth?: number; minHeight?: number; toolbar?: ReactNode; }
export type DockCommand =
  | { requestId: string; kind: "activate"; panelId: string }
  | { requestId: string; kind: "reset" };
export interface DockCommandResult {
  requestId: string;
  status: "applied" | "rejected" | "superseded";
  error?: string;
}
export interface DockWorkspaceProps {
  panels: readonly DockPanel[];
  defaultLayout: DockLayout;
  registration?: DockingRegistration;
  actions: readonly ActionPresentation[];
  /** Shows the drag/Space onboarding hint in the layout bar. Default true. */
  hints?: boolean;
  menus?: readonly MenuDefinition[];
  onLayoutChange?: (layout: DockLayout) => void;
  command?: DockCommand;
  onCommandResult?: (result: DockCommandResult) => void;
}
type Drag = { type: "panel"; panelId: string; startX: number; startY: number; rect: DockRect; moved: boolean }
  | { type: "split"; separator: DockSeparator; startX: number; startY: number; ratio: number }
  | { type: "float-resize"; groupId: string; startX: number; startY: number; rect: DockRect; minWidth: number; minHeight: number };
type Drop = { targetId: string | null; placement: DockPlacement; rect: DockRect };
type PendingCommand = { command: DockCommand; generation: number; scope: string; identity: object };
type PendingActivation = { request: DockPanelActivationRequest; generation: number; scope: string; identity: object };
const positioned = (rect: DockRect): CSSProperties => ({ left: rect.x, top: rect.y, width: rect.width, height: rect.height });
const legacyMetric = (separator: DockSeparator) => {
  const { id, ratio } = separator.node;
  if (id === "library-split") return { label: "Resize library", value: Math.round(ratio * 1440), min: 176, max: 420, fromValue: (value: number) => Math.max(176, Math.min(420, value)) / 1440, direction: 1 };
  if (id === "properties-split") return { label: "Resize properties", value: Math.round((1 - ratio) * 1000), min: 220, max: 440, fromValue: (value: number) => 1 - Math.max(220, Math.min(440, value)) / 1000, direction: -1 };
  if (id === "bottom-split") return { label: "Resize bottom panel", value: Math.round((1 - ratio) * 900), min: 92, max: 360, fromValue: (value: number) => 1 - Math.max(92, Math.min(360, value)) / 900, direction: -1 };
  return { label: `Resize ${separator.node.axis === "horizontal" ? "columns" : "rows"}`, value: Math.round(ratio * 100), min: Math.round(separator.minRatio * 100), max: Math.round(separator.maxRatio * 100), fromValue: (value: number) => Math.max(separator.minRatio, Math.min(separator.maxRatio, value / 100)), direction: 1 };
};
const normalizeCurrentLibrary = (library: DockLayoutLibrary, ids: readonly string[], fallback: DockLayout): DockLayoutLibrary => ({ ...library, current: normalizeLayout(library.current, ids, fallback) });
const dockingHintText = "Drag tabs to dock · Space: maximize · Hold Space: menus";

export function DockWorkspace({ panels, defaultLayout, registration, actions, hints = true, menus = [], onLayoutChange, command, onCommandResult }: DockWorkspaceProps) {
  const ids = panels.map((panel) => panel.id);
  const idsKey = JSON.stringify(ids);
  const registry = new Map(panels.map((panel) => [panel.id, panel]));
  const initial = useMemo(() => normalizeLayout(registration?.defaultLayout ?? defaultLayout, ids, defaultLayout), [idsKey, registration?.defaultLayout, defaultLayout]);
  const currentIds = useRef(ids);
  const currentInitial = useRef(initial);
  currentIds.current = ids;
  currentInitial.current = initial;
  const [library, setLibrary] = useState<DockLayoutLibrary>(() => ({ current: initial, layouts: {}, selected: "" }));
  const [preview, setPreview] = useState<DockLayout | null>(null);
  const [bounds, setBounds] = useState({ width: 1200, height: 720 });
  const [maximized, setMaximized] = useState<string | null>(null);
  const [context, setContext] = useState<string | null>(null);
  const [point, setPoint] = useState({ x: 300, y: 200 });
  const [drop, setDrop] = useState<Drop | null>(null);
  const [movingPanel, setMovingPanel] = useState<string | null>(null);
  const [moveTarget, setMoveTarget] = useState("");
  const [layoutsOpen, setLayoutsOpen] = useState(false);
  const [layoutName, setLayoutName] = useState("");
  const [error, setError] = useState("");
  const [notice, setNotice] = useState("");
  const [hintsDismissed, setHintsDismissed] = useState<boolean | null>(() => registration?.preferenceAdapter ? null : false);
  const windowHost = registration?.windowHost;
  const [ownership, setOwnership] = useState(() => ({ host: windowHost, ids: windowHost?.ownedPanelIds }));
  const ownershipIds = ownership.host === windowHost ? ownership.ids : windowHost?.ownedPanelIds;
  const [detached, setDetached] = useState<ReadonlySet<string>>(new Set());
  const ownedIds = ids.filter((id) => ownershipIds ? ownershipIds.includes(id) : !detached.has(id));
  const ownedIdsKey = JSON.stringify(ownedIds);
  const owned = new Set(ownedIds);
  const persistenceScope = registration ? layoutPreferenceNamespace(registration) : "session";
  const loadIdentity = useMemo(() => ({}), [persistenceScope, registration?.version, registration?.preferenceAdapter]);
  const consumedActivation = useRef<DockPanelActivationRequest | undefined>(undefined);
  const pendingActivation = useRef<PendingActivation | undefined>(undefined);
  const activationFocus = useRef<{ id: string; generation: number; scope: string } | null>(null);
  const [detaching, setDetaching] = useState<string | null>(null);
  const [readyTick, setReadyTick] = useState(0);
  const root = useRef<HTMLDivElement>(null);
  const moveDialog = useRef<HTMLDivElement>(null);
  const drag = useRef<Drag | null>(null);
  const snapshot = useRef(library);
  const previewRef = useRef<DockLayout | null>(null);
  const dirty = useRef(false);
  const saveQueue = useRef(Promise.resolve());
  const commandState = useRef<{ observedId?: string; pending?: PendingCommand; result?: DockCommandResult }>({});
  const initialization = useRef<{ generation: number; identity: object | null; loaded: boolean; ownershipReady: boolean }>({ generation: 0, identity: null, loaded: !registration || !registration.preferenceAdapter, ownershipReady: !windowHost || windowHost.ownedPanelIds !== undefined || !windowHost.subscribeOwnedPanels });
  snapshot.current = library;
  const layout = preview ?? library.current;
  // Saved intent retains former positions; recovery is restricted to currently owned IDs.
  const visibleLayout = normalizeLayout(layout, ownedIds);
  const geometry = computeGeometry(visibleLayout, panels, bounds);
  const hotbox = useSpaceHotbox({ viewportId: context && owned.has(context) ? context : null, point, delay: registration?.hotboxDelayMs, toggle: (id) => setMaximized((current) => current === id ? null : id) });
  const persist = (next: DockLayoutLibrary) => {
    if (!registration) return;
    saveQueue.current = saveQueue.current.then(async () => {
      const result = await saveLayoutLibrary(registration, next);
      if (!result.ok) setError(result.error?.message ?? "Could not save layouts.");
    });
  };
  const updateLibrary = (next: DockLayoutLibrary, layoutChanged = true) => {
    dirty.current = true;
    snapshot.current = next;
    setLibrary(next);
    setPreview(null); previewRef.current = null;
    if (layoutChanged && ownershipIds === undefined) onLayoutChange?.(normalizeLayout(next.current, ownedIds));
    persist(next);
  };
  const commit = (next: DockLayout) => { updateLibrary({ ...snapshot.current, current: next }); setMaximized(null); };
  const resetLayout = () => { updateLibrary({ ...snapshot.current, selected: "", current: initial }); setMaximized(null); };
  const showPreview = (next: DockLayout) => { previewRef.current = next; setPreview(next); };
  const dismissHints = () => {
    setHintsDismissed(true);
    if (registration) void saveDockingHintsDismissed(registration).then((result) => { if (!result.ok) setError(result.error?.message ?? "Could not save docking hints."); });
  };
  const showHint = hints && hintsDismissed === false;
  useEffect(() => {
    const sameIdentity = initialization.current.identity === loadIdentity;
    const generation = sameIdentity ? initialization.current.generation : initialization.current.generation + 1;
    const scope = `${persistenceScope}|${idsKey}`;
    const pending = commandState.current.pending;
    if (pending && (pending.scope !== scope || pending.identity !== loadIdentity)) {
      commandState.current.pending = undefined;
      reportCommand({ requestId: pending.command.requestId, status: "superseded" });
    }
    if (pendingActivation.current && (pendingActivation.current.scope !== scope || pendingActivation.current.identity !== loadIdentity)) pendingActivation.current = undefined;
    initialization.current = { ...initialization.current, generation, identity: loadIdentity, loaded: !registration || !registration.preferenceAdapter };
    let cancelled = false;
    if (!sameIdentity) dirty.current = false;
    if (registration) void loadLayoutLibraryWithCurrentContext(registration, () => ({ panels: currentIds.current, fallback: currentInitial.current })).then((result) => {
      if (!cancelled && initialization.current.generation === generation) {
        const loadedLibrary = normalizeCurrentLibrary(result.library, currentIds.current, currentInitial.current);
        initialization.current.loaded = true;
        if (!dirty.current) { snapshot.current = loadedLibrary; setLibrary(loadedLibrary); if (result.error) setError(result.error.message); }
        setReadyTick((tick) => tick + 1);
      }
    });
    else setReadyTick((tick) => tick + 1);
    return () => { cancelled = true; };
  }, [loadIdentity]);
  useEffect(() => {
    if (!registration?.preferenceAdapter) { setHintsDismissed(false); return; }
    let cancelled = false;
    setHintsDismissed(null);
    void loadDockingHintsDismissed(registration).then((dismissed) => { if (!cancelled) setHintsDismissed(dismissed); });
    return () => { cancelled = true; };
  }, [registration?.appId, registration?.preferenceAdapter]);
  useEffect(() => {
    const request = registration?.panelActivation;
    if (!request) { consumedActivation.current = undefined; pendingActivation.current = undefined; return; }
    const previous = consumedActivation.current;
    if (!(previous?.panelId === request.panelId && previous.requestId === request.requestId)) {
      consumedActivation.current = { ...request };
      pendingActivation.current = { request: { ...request }, generation: initialization.current.generation, scope: `${persistenceScope}|${idsKey}`, identity: loadIdentity };
    }
    const pending = pendingActivation.current;
    if (!pending || !initialization.current.loaded || !initialization.current.ownershipReady) return;
    pendingActivation.current = undefined;
    if (pending.generation !== initialization.current.generation || pending.scope !== `${persistenceScope}|${idsKey}` || pending.identity !== loadIdentity) return;
    // DockCommand is the result-bearing channel, so a simultaneous pending or newly observed command wins.
    if (commandState.current.pending || (command && commandState.current.observedId !== command.requestId)) return;
    if (!ids.includes(pending.request.panelId) || !owned.has(pending.request.panelId)) return;
    activationFocus.current = { id: pending.request.panelId, generation: pending.generation, scope: pending.scope };
    // Registration and activation can arrive together before the IDs effect runs.
    commit(activatePanel(normalizeLayout(snapshot.current.current, ids, initial), pending.request.panelId));
  }, [registration?.panelActivation?.panelId, registration?.panelActivation?.requestId, ownedIdsKey, idsKey, persistenceScope, readyTick, command, loadIdentity]);
  useLayoutEffect(() => {
    const focus = activationFocus.current;
    if (!focus) return;
    activationFocus.current = null;
    if (focus.generation !== initialization.current.generation || focus.scope !== `${persistenceScope}|${idsKey}`) return;
    const panel = [...(root.current?.querySelectorAll<HTMLElement>("[data-dock-panel]") ?? [])].find((element) => element.dataset.dockPanel === focus.id);
    if (owned.has(focus.id) && panel && !panel.hidden) panel.focus({ preventScroll: true });
  }, [library.current, maximized]);
  useEffect(() => {
    const pending = commandState.current.pending;
    const scope = `${persistenceScope}|${idsKey}`;
    if (pending && pending.scope !== scope) {
      commandState.current.pending = undefined;
      reportCommand({ requestId: pending.command.requestId, status: "superseded" });
    }
    if (pendingActivation.current && pendingActivation.current.scope !== scope) pendingActivation.current = undefined;
    snapshot.current = normalizeCurrentLibrary(snapshot.current, ids, initial);
    setLibrary((current) => normalizeCurrentLibrary(current, ids, initial));
  }, [idsKey]);
  useLayoutEffect(() => {
    const publish = (ids: readonly string[]) => { initialization.current.ownershipReady = true; setOwnership({ host: windowHost, ids: [...ids] }); setReadyTick((tick) => tick + 1); };
    setOwnership({ host: windowHost, ids: windowHost?.ownedPanelIds });
    initialization.current.ownershipReady = !windowHost || windowHost.ownedPanelIds !== undefined || !windowHost.subscribeOwnedPanels;
    if (initialization.current.ownershipReady) setReadyTick((tick) => tick + 1);
    if (windowHost?.subscribeOwnedPanels) return windowHost.subscribeOwnedPanels(publish);
    // Older custom hosts only report returns; the shared host always sends complete ownership.
    return windowHost?.subscribeReturnedPanels?.((returned) => {
      setDetached((current) => { const next = new Set(current); returned.forEach((id) => next.delete(id)); return next; });
      setNotice("Panel returned to this workspace.");
    });
  }, [windowHost]);
  useEffect(() => {
    if (maximized && !owned.has(maximized)) setMaximized(null);
    if (context && !owned.has(context)) setContext(null);
    if (movingPanel && !owned.has(movingPanel)) setMovingPanel(null);
    drag.current = null; setDrop(null); setPreview(null); previewRef.current = null;
  }, [ownedIdsKey]);
  useEffect(() => {
    if (ownershipIds !== undefined) onLayoutChange?.(normalizeLayout(library.current, ownedIds));
  }, [library.current, ownedIdsKey]);
  useLayoutEffect(() => {
    const element = root.current;
    if (!element) return;
    const measure = () => { const rect = element.getBoundingClientRect(); if (rect.width > 0 && rect.height > 0) setBounds({ width: rect.width, height: rect.height }); };
    measure();
    const observer = typeof ResizeObserver === "undefined" ? null : new ResizeObserver(measure);
    observer?.observe(element);
    window.addEventListener("resize", measure);
    return () => { observer?.disconnect(); window.removeEventListener("resize", measure); };
  }, []);
  useLayoutEffect(() => { if (movingPanel) moveDialog.current?.querySelector<HTMLSelectElement>("select")?.focus(); }, [movingPanel]);
  const focusPanel = (id: string) => queueMicrotask(() => {
    const host = [...(root.current?.querySelectorAll<HTMLElement>("[data-dock-panel]") ?? [])].find((element) => element.dataset.dockPanel === id);
    host?.focus({ preventScroll: true });
  });
  const detach = async (id: string) => {
    if (!registration?.windowHost || detaching) return;
    setDetaching(id); setMovingPanel(null); setError("");
    try {
      await registration.windowHost.detachPanel(id);
      if (windowHost?.ownedPanelIds !== undefined) setOwnership({ host: windowHost, ids: [...windowHost.ownedPanelIds] });
      else setDetached((current) => new Set([...current, id]));
      setMaximized(null); setContext(null); setNotice(`${registry.get(id)?.title ?? id} moved to a new window.`);
    } catch (error) { setError(error instanceof Error ? error.message : "Could not open the new window. The panel remains here."); }
    finally { setDetaching(null); }
  };
  const move = (id: string, target: string | null, placement: DockPlacement, rect?: DockRect) => {
    commit(movePanel(snapshot.current.current, id, target, placement, rect));
    setMovingPanel(null); setNotice(`${registry.get(id)?.title ?? id} ${placement === "float" ? "floated in workspace" : "docked"}.`); focusPanel(id);
  };
  const beginPanel = (event: PointerEvent, panelId: string) => {
    if (event.button !== 0 || (event.target as Element).closest('[data-no-drag]')) return;
    const rect = geometry.panels[panelId];
    if (!rect) return;
    drag.current = { type: "panel", panelId, startX: event.clientX, startY: event.clientY, rect, moved: false };
    event.currentTarget.setPointerCapture?.(event.pointerId);
  };
  const localPoint = (event: PointerEvent) => {
    const rect = root.current?.getBoundingClientRect();
    return { x: event.clientX - (rect?.left ?? 0) + (root.current?.scrollLeft ?? 0), y: event.clientY - (rect?.top ?? 0) + (root.current?.scrollTop ?? 0) };
  };
  const findDrop = (event: PointerEvent, active: Extract<Drag, { type: "panel" }>): Drop => {
    const point = localPoint(event);
    const target = [...geometry.groups].reverse().find((group) => point.x >= group.x && point.y >= group.y && point.x <= group.x + group.width && point.y <= group.y + group.height && !group.group.panels.includes(active.panelId));
    if (!target) return { targetId: null, placement: "float", rect: clampRect({ ...active.rect, x: active.rect.x + event.clientX - active.startX, y: active.rect.y + event.clientY - active.startY }, bounds) };
    const x = (point.x - target.x) / target.width, y = (point.y - target.y) / target.height;
    const edge = Math.min(x, 1 - x, y, 1 - y);
    const placement: DockPlacement = target.floating || edge > .24 ? "center" : edge === x ? "left" : edge === 1 - x ? "right" : edge === y ? "top" : "bottom";
    return { targetId: target.group.active, placement, rect: target };
  };
  const pointerMove = (event: PointerEvent) => {
    const active = drag.current;
    if (!active) return;
    const dx = event.clientX - active.startX, dy = event.clientY - active.startY;
    if (active.type === "panel") {
      if (!active.moved && Math.hypot(dx, dy) < 5) return;
      active.moved = true;
      setDrop(findDrop(event, active));
    } else if (active.type === "split") {
      const ratio = active.ratio + (active.separator.node.axis === "horizontal" ? dx : dy) / active.separator.span;
      showPreview(resizeSplit(snapshot.current.current, active.separator.node.id, Math.max(active.separator.minRatio, Math.min(active.separator.maxRatio, ratio))));
    } else {
      showPreview(updateFloat(snapshot.current.current, active.groupId, clampRect({ ...active.rect, width: active.rect.width + dx, height: active.rect.height + dy }, bounds, { width: active.minWidth, height: active.minHeight })));
    }
  };
  const pointerUp = (event: PointerEvent) => {
    const active = drag.current;
    drag.current = null;
    setDrop(null);
    if (!active) return;
    if (active.type === "panel" && active.moved) {
      if (registration?.windowHost && (event.clientX < 0 || event.clientY < 0 || event.clientX > window.innerWidth || event.clientY > window.innerHeight)) { void detach(active.panelId); return; }
      const target = findDrop(event, active);
      const existingFloat = layout.floating.find((window) => window.group.panels.includes(active.panelId));
      if (existingFloat && target.placement === "float") commit(updateFloat(snapshot.current.current, existingFloat.group.id, target.rect));
      else move(active.panelId, target.targetId, target.placement, target.rect);
    } else if (previewRef.current) commit(previewRef.current);
  };
  const cancelDrag = () => { drag.current = null; setDrop(null); setPreview(null); previewRef.current = null; };
  const openMove = (panelId: string) => { setMovingPanel((current) => current === panelId ? null : panelId); setMoveTarget(ids.find((id) => id !== panelId && owned.has(id)) ?? ""); };
  const checkedName = () => {
    const name = layoutName.trim();
    if (!name || name.length > 80 || ["__proto__", "constructor", "prototype"].includes(name)) { setError("Enter a layout name between 1 and 80 characters."); return null; }
    return name;
  };
  const reportCommand = (result: DockCommandResult) => {
    commandState.current.result = result;
    onCommandResult?.(result);
  };
  useEffect(() => {
    if (!command) return;
    if (commandState.current.observedId === command.requestId) return;
    commandState.current.observedId = command.requestId;
    const pending = commandState.current.pending;
    commandState.current.pending = undefined;
    if (pending) reportCommand({ requestId: pending.command.requestId, status: "superseded" });
    if (!/^[\x20-\x7e]{1,128}$/.test(command.requestId)) {
      reportCommand({ requestId: command.requestId, status: "rejected", error: "Invalid request ID." });
      return;
    }
    commandState.current.pending = { command, generation: initialization.current.generation, scope: `${persistenceScope}|${idsKey}`, identity: loadIdentity };
    setReadyTick((tick) => tick + 1);
  }, [command]);
  useEffect(() => {
    const pending = commandState.current.pending;
    if (!pending || !initialization.current.loaded || !initialization.current.ownershipReady) return;
    commandState.current.pending = undefined;
    if (pending.generation !== initialization.current.generation || pending.scope !== `${persistenceScope}|${idsKey}` || pending.identity !== loadIdentity) {
      reportCommand({ requestId: pending.command.requestId, status: "superseded" });
      return;
    }
    if (pending.command.kind === "reset") {
      resetLayout();
      reportCommand({ requestId: pending.command.requestId, status: "applied" });
      return;
    }
    if (!ids.includes(pending.command.panelId)) {
      reportCommand({ requestId: pending.command.requestId, status: "rejected", error: "Panel is not registered." });
      return;
    }
    if (!owned.has(pending.command.panelId)) {
      reportCommand({ requestId: pending.command.requestId, status: "rejected", error: "Panel is not owned by this workspace." });
      return;
    }
    commit(activatePanel(normalizeLayout(snapshot.current.current, ids, initial), pending.command.panelId));
    reportCommand({ requestId: pending.command.requestId, status: "applied" });
  }, [readyTick, ownedIdsKey, idsKey, persistenceScope, loadIdentity]);
  return <section className="atelier-dock-workbench" aria-label="Docking workspace">
    <div className="atelier-layout-bar">
      <button type="button" aria-expanded={layoutsOpen} onClick={() => setLayoutsOpen((open) => !open)}>Layouts{library.selected ? ` · ${library.selected}` : ""}</button>
      {showHint ? <span>{dockingHintText}<button type="button" aria-label="Dismiss docking hints" onClick={dismissHints}>×</button></span> : null}
      {maximized ? <button type="button" onClick={() => setMaximized(null)}>Restore layout</button> : null}
      {detaching ? <span role="status">Opening {registry.get(detaching)?.title} in a new window…</span> : null}
      {error ? <span role="alert">{error}<button type="button" aria-label="Dismiss layout error" onClick={() => setError("")}>×</button></span> : null}
    </div>
    {layoutsOpen ? <div className="atelier-layout-controls" role="region" aria-label="Saved layouts">
      <label>Saved layout<select aria-label="Saved layout" value={library.selected} onChange={(event) => { const name = event.target.value; if (name && library.layouts[name]) { updateLibrary({ ...snapshot.current, selected: name, current: normalizeLayout(library.layouts[name], ids, initial) }); setLayoutName(name); setMaximized(null); } }}><option value="">Choose a layout</option>{Object.keys(library.layouts).map((name) => <option key={name}>{name}</option>)}</select></label>
      <label>Layout name<input aria-label="Layout name" value={layoutName} maxLength={80} onChange={(event) => setLayoutName(event.target.value)} /></label>
      <button type="button" onClick={() => { const name = checkedName(); if (name) { updateLibrary({ ...snapshot.current, selected: name, layouts: { ...library.layouts, [name]: library.current } }, false); setNotice(`Saved layout ${name}.`); } }}>Save layout</button>
      <button type="button" disabled={!library.selected} onClick={() => { const name = checkedName(); if (!name) return; if (name !== library.selected && Object.hasOwn(library.layouts, name)) { setError("A layout already has that name."); return; } const layouts = { ...library.layouts }; const selected = layouts[library.selected]; delete layouts[library.selected]; layouts[name] = selected; updateLibrary({ ...snapshot.current, selected: name, layouts }, false); }}>Rename layout</button>
      <button type="button" disabled={!library.selected} onClick={() => { const layouts = { ...library.layouts }; delete layouts[library.selected]; updateLibrary({ ...snapshot.current, selected: "", layouts }, false); setLayoutName(""); }}>Delete layout</button>
      <button type="button" onClick={resetLayout}>Reset layout</button>
      {hints && hintsDismissed === true ? <small>{dockingHintText}</small> : null}
      {!registration?.preferenceAdapter ? <small>Layouts stay in this session.</small> : null}
    </div> : null}
    <div className="atelier-dock-surface" ref={root} onPointerMove={pointerMove} onPointerUp={pointerUp} onPointerCancel={cancelDrag} onPointerLeave={() => { if (!drag.current) setContext(null); }} onKeyDown={(event) => { if (event.key === "Escape") { cancelDrag(); if (movingPanel) { focusPanel(movingPanel); setMovingPanel(null); } } }}>
      <div className="atelier-dock-canvas" style={{ width: maximized ? bounds.width : geometry.width, height: maximized ? bounds.height : geometry.height }}>
        {panels.map((panel) => {
          const placement = geometry.panels[panel.id];
          const visible = owned.has(panel.id) && Boolean(placement?.visible) && (!maximized || maximized === panel.id);
          const rect = maximized === panel.id ? { x: root.current?.scrollLeft ?? 0, y: root.current?.scrollTop ?? 0, width: bounds.width, height: bounds.height } : placement ?? { x: 0, y: 0, width: 0, height: 0 };
          return <article key={panel.id} data-dock-panel={panel.id} data-viewport={panel.viewport || undefined} data-floating={Boolean(placement?.floating)} data-maximized={maximized === panel.id} tabIndex={0} aria-label={panel.title} hidden={!visible} className={`atelier-dock-panel${panel.viewport ? " atelier-dock-panel--viewport" : ""}`} style={{ ...positioned(rect), zIndex: maximized === panel.id ? 100 : placement?.zIndex }} onPointerMove={(event) => { if (!drag.current) { setContext(panel.viewport ? panel.id : null); setPoint({ x: event.clientX || 300, y: event.clientY || 200 }); } }} onFocus={() => setContext(panel.viewport ? panel.id : null)}>
            <header className="atelier-dock-panel__header" onPointerDown={(event) => beginPanel(event, panel.id)}>
              <div role="tablist" aria-label={`${panel.title} tabs`} className="atelier-dock-tabs">
                {(placement?.group.panels ?? [panel.id]).map((id) => <button key={id} type="button" role="tab" aria-selected={id === placement?.group.active} tabIndex={id === placement?.group.active ? 0 : -1} onPointerDown={(event) => { event.stopPropagation(); beginPanel(event, id); }} onClick={() => { if (drag.current?.type === "panel" && drag.current.moved) return; commit(activatePanel(snapshot.current.current, id)); focusPanel(id); }} onKeyDown={(event) => {
                  const group = placement?.group.panels ?? [];
                  if (!["ArrowLeft", "ArrowRight", "Home", "End"].includes(event.key)) return;
                  event.preventDefault();
                  const index = event.key === "Home" ? 0 : event.key === "End" ? group.length - 1 : (group.indexOf(id) + (event.key === "ArrowRight" ? 1 : -1) + group.length) % group.length;
                  const next = group[index]; if (next) { commit(activatePanel(snapshot.current.current, next)); queueMicrotask(() => { const host = [...(root.current?.querySelectorAll<HTMLElement>("[data-dock-panel]") ?? [])].find((element) => element.dataset.dockPanel === next); host?.querySelector<HTMLElement>('[role="tab"][aria-selected="true"]')?.focus(); }); }
                }}>{registry.get(id)?.title ?? `Unavailable panel: ${id}`}</button>)}
              </div>
              <div className="atelier-dock-panel__tools" data-no-drag="true">{owned.has(panel.id) ? panel.toolbar : null}{panel.viewport ? <button type="button" aria-label={`${maximized === panel.id ? "Restore" : "Maximize"} ${panel.title}`} title="Tap Space over this viewport" onClick={() => setMaximized((current) => current === panel.id ? null : panel.id)}>{maximized === panel.id ? "↙" : "↗"}</button> : null}<button type="button" aria-label={`Move ${panel.title}`} aria-expanded={movingPanel === panel.id} onClick={() => openMove(panel.id)}>⋮</button></div>
            </header>
            <div className="atelier-dock-panel__content">{owned.has(panel.id) ? <PanelErrorBoundary panelId={panel.id}>{panel.content}</PanelErrorBoundary> : null}</div>
            {placement?.floating && !maximized ? <div role="separator" tabIndex={0} aria-label={`Resize floating ${panel.title}`} aria-valuenow={Math.round(placement.width)} aria-valuemin={Math.min(panel.minWidth ?? 180, bounds.width)} aria-valuemax={bounds.width} className="atelier-dock-float-resize" onPointerDown={(event) => { event.preventDefault(); drag.current = { type: "float-resize", groupId: placement.group.id, startX: event.clientX, startY: event.clientY, rect: placement, minWidth: panel.minWidth ?? 180, minHeight: panel.minHeight ?? 100 }; event.currentTarget.setPointerCapture?.(event.pointerId); }} onKeyDown={(event) => { if (!event.key.startsWith("Arrow")) return; event.preventDefault(); const rect = clampRect({ ...placement, width: placement.width + (event.key === "ArrowRight" ? 16 : event.key === "ArrowLeft" ? -16 : 0), height: placement.height + (event.key === "ArrowDown" ? 16 : event.key === "ArrowUp" ? -16 : 0) }, bounds, { width: panel.minWidth ?? 180, height: panel.minHeight ?? 100 }); commit(updateFloat(snapshot.current.current, placement.group.id, rect)); }} /> : null}
          </article>;
        })}
        {!maximized ? geometry.separators.map((separator) => {
          const metric = legacyMetric(separator);
          return <div key={separator.node.id} role="separator" aria-label={metric.label} aria-orientation={separator.node.axis === "horizontal" ? "vertical" : "horizontal"} aria-valuemin={metric.min} aria-valuemax={metric.max} aria-valuenow={metric.value} tabIndex={0} className={`atelier-dock-separator atelier-dock-separator--${separator.node.axis}`} style={positioned(separator)} onPointerDown={(event) => { event.preventDefault(); drag.current = { type: "split", separator, startX: event.clientX, startY: event.clientY, ratio: Math.max(separator.minRatio, Math.min(separator.maxRatio, separator.node.ratio)) }; event.currentTarget.setPointerCapture?.(event.pointerId); }} onKeyDown={(event) => {
            const increase = separator.node.axis === "horizontal" ? "ArrowRight" : "ArrowDown", decrease = separator.node.axis === "horizontal" ? "ArrowLeft" : "ArrowUp";
            if (![increase, decrease, "Home", "End"].includes(event.key)) return;
            event.preventDefault();
            const value = event.key === "Home" ? metric.min : event.key === "End" ? metric.max : metric.value + (event.key === increase ? 1 : -1) * metric.direction * (separator.node.id.endsWith("-split") && ["library-split", "properties-split", "bottom-split"].includes(separator.node.id) ? 16 : 2);
            commit(resizeSplit(snapshot.current.current, separator.node.id, metric.fromValue(value)));
          }} />;
        }) : null}
        {drop ? <div className={`atelier-dock-drop atelier-dock-drop--${drop.placement}`} style={positioned(drop.rect)}><div className="atelier-dock-drop__preview" /><span>{drop.placement === "float" ? "Float in workspace" : drop.placement === "center" ? "Add as tab" : `Dock ${drop.placement}`}</span><div className="atelier-dock-targets"><i>↑</i><i>←</i><i>Tabs</i><i>→</i><i>↓</i></div></div> : null}
        {movingPanel ? <div ref={moveDialog} className="atelier-dock-move" role="dialog" aria-label={`Move ${registry.get(movingPanel)?.title ?? movingPanel}`}>
          <strong>Move {registry.get(movingPanel)?.title}</strong>
          <label>Target panel<select aria-label="Target panel" value={moveTarget} onChange={(event) => setMoveTarget(event.target.value)}>{panels.filter((panel) => panel.id !== movingPanel && owned.has(panel.id)).map((panel) => <option key={panel.id} value={panel.id}>{panel.title}</option>)}</select></label>
          <div>{(["left", "right", "top", "bottom", "center"] as const).map((placement) => <button key={placement} type="button" disabled={!moveTarget} onClick={() => move(movingPanel, moveTarget, placement)}>{placement === "center" ? "Add as tab" : `Dock ${placement}`}</button>)}<button type="button" disabled={!moveTarget} onClick={() => { commit(swapPanels(snapshot.current.current, movingPanel, moveTarget)); setMovingPanel(null); focusPanel(movingPanel); }}>Swap panels</button></div>
          <button type="button" onClick={() => move(movingPanel, null, "float", clampRect({ x: 60, y: 60, width: 420, height: 300 }, bounds))}>Float in workspace</button>
          {registration?.windowHost ? <button type="button" disabled={Boolean(detaching)} onClick={() => void detach(movingPanel)}>Move to new window</button> : null}
          <button type="button" onClick={() => { focusPanel(movingPanel); setMovingPanel(null); }}>Cancel</button>
        </div> : null}
      </div>
    </div>
    <div className="atelier-dock-announcement" role="status" aria-live="polite">{notice}</div>
    {hotbox ? <div role="dialog" aria-label="Hotbox" className="atelier-hotbox" style={{ left: hotbox.x, top: hotbox.y, "--hotbox-y": `${hotbox.y}px` } as CSSProperties}><strong>Hotbox</strong><span>Release Space to close</span><MenuBar menus={menus.length ? menus : [{ id: "commands", label: "Commands", items: actions.map((action) => ({ id: action.id, actionId: action.id })) }]} actions={actions} /></div> : null}
  </section>;
}
