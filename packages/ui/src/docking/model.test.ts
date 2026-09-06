import { describe, expect, it } from "vitest";
import { clampRect, computeGeometry, movePanel, normalizeLayout, resizeSplit, swapPanels, type DockLayout } from "./model";
import { loadLayoutLibrary, saveLayoutLibrary } from "./persistence";
import { createMemoryPreferenceAdapter } from "../settings";

const initial: DockLayout = { version: 1, root: { kind: "split", id: "main", axis: "horizontal", ratio: .5, first: { kind: "tabs", id: "left", panels: ["a"], active: "a" }, second: { kind: "tabs", id: "right", panels: ["b", "c"], active: "b" } }, floating: [] };
describe("docking model", () => {
  it("moves a pane to tabs without mutating its prior layout, then floats and redocks it", () => {
    const before = JSON.stringify(initial);
    const tabbed = movePanel(initial, "a", "b", "center");
    expect(tabbed.root).toMatchObject({ kind: "tabs", panels: ["b", "c", "a"], active: "a" });
    expect(JSON.stringify(initial)).toBe(before);
    const floating = movePanel(tabbed, "a", null, "float", { x: 30, y: 40, width: 300, height: 200 });
    expect(floating.floating[0]).toMatchObject({ group: { panels: ["a"] }, x: 30 });
    const docked = movePanel(floating, "a", "b", "left");
    expect(docked.floating).toEqual([]);
    expect(docked.root).toMatchObject({ kind: "split", axis: "horizontal", first: { panels: ["a"] }, second: { panels: ["b", "c"] } });
  });
  it("swaps viewports and keeps unrelated tabs", () => {
    expect(swapPanels(initial, "a", "b").root).toMatchObject({ first: { panels: ["b"], active: "b" }, second: { panels: ["a", "c"], active: "a" } });
  });
  it("rejects cycles, duplicate IDs, unknown versions and nonfinite geometry safely", () => {
    const cycle: Record<string, unknown> = { kind: "split", id: "cycle", axis: "horizontal", ratio: .5 };
    cycle.first = cycle; cycle.second = initial.root;
    expect(normalizeLayout({ version: 1, root: cycle, floating: [] }, ["a", "b", "c"], initial)).toEqual(initial);
    expect(normalizeLayout({ ...initial, version: 99 }, ["a", "b", "c"], initial)).toEqual(initial);
    const duplicate = { version: 1, root: { kind: "tabs", id: "t", panels: ["a", "a"], active: "a" }, floating: [] };
    expect(normalizeLayout(duplicate, ["a", "b", "c"], initial)).toEqual(initial);
    expect(clampRect({ x: Infinity, y: -400, width: NaN, height: 9999 }, { width: 500, height: 400 })).toEqual({ x: 0, y: 0, width: 360, height: 400 });
  });
  it("removes missing registrations and adds newly registered panels", () => {
    const restored = normalizeLayout(initial, ["a", "d"], initial);
    expect(restored.root).toMatchObject({ panels: ["a", "d"], active: "a" });
  });
  it("respects minima and provides a scrollable minimum canvas on narrow displays", () => {
    const panels = [{ id: "a", minWidth: 200, minHeight: 100 }, { id: "b", minWidth: 300, minHeight: 100 }, { id: "c", minWidth: 100, minHeight: 100 }];
    const geometry = computeGeometry(resizeSplit(initial, "main", .01), panels, { width: 1000, height: 600 });
    expect(geometry.panels.a.width).toBe(200);
    const narrow = computeGeometry(initial, panels, { width: 200, height: 80 });
    expect(narrow.width).toBe(506);
    expect(narrow.panels.b.width).toBe(300);
    expect(narrow.height).toBe(100);
  });
  it("persists named layouts in an application namespace and validates reloads", async () => {
    const adapter = createMemoryPreferenceAdapter();
    await saveLayoutLibrary({ appId: "one", preferenceAdapter: adapter }, { current: initial, selected: "Editing", layouts: { Editing: initial } });
    expect((await loadLayoutLibrary({ appId: "one", preferenceAdapter: adapter }, ["a", "b", "c"], initial)).library.layouts.Editing).toEqual(initial);
    expect((await loadLayoutLibrary({ appId: "two", preferenceAdapter: adapter }, ["a", "b", "c"], initial)).library.layouts).toEqual({});
    await adapter.write("one:layouts:default:main", 1, { library: "{bad json" });
    const broken = await loadLayoutLibrary({ appId: "one", preferenceAdapter: adapter }, ["a", "b", "c"], initial);
    expect(broken.library.current).toEqual(initial);
    expect(broken.error).toBeTruthy();
  });
  it("isolates saved layouts by stable project and window even with one shared adapter", async () => {
    const preferenceAdapter = createMemoryPreferenceAdapter();
    const main = { appId: "shared-app", preferenceAdapter, workspaceId: "project-a", windowId: "main" };
    await saveLayoutLibrary(main, { current: initial, selected: "Editing", layouts: { Editing: initial } });
    expect((await loadLayoutLibrary({ ...main, windowId: "child" }, ["a", "b", "c"], initial)).library.layouts).toEqual({});
    expect((await loadLayoutLibrary({ ...main, workspaceId: "project-b" }, ["a", "b", "c"], initial)).library.layouts).toEqual({});
    expect((await loadLayoutLibrary(main, ["a", "b", "c"], initial)).library.selected).toBe("Editing");
  });
  it("uses host project/window identity as the default preference scope", async () => {
    const preferenceAdapter = createMemoryPreferenceAdapter();
    const windowHost = { persistenceScope: { workspaceId: "host-project", windowId: "host-window" }, ownedPanelIds: ["a"], detachPanel: async () => {}, subscribeOwnedPanels: () => () => {} };
    await saveLayoutLibrary({ appId: "shared-app", preferenceAdapter, windowHost }, { current: initial, selected: "Owned", layouts: { Owned: initial } });
    expect((await loadLayoutLibrary({ appId: "shared-app", preferenceAdapter, workspaceId: "host-project", windowId: "host-window" }, ["a"], initial)).library.selected).toBe("Owned");
    expect((await loadLayoutLibrary({ appId: "shared-app", preferenceAdapter }, ["a"], initial)).library.layouts).toEqual({});
  });

  it("reports a generic opt-in warning when version 1 layouts contain unknown panel IDs", async () => {
    const preferenceAdapter = createMemoryPreferenceAdapter();
    const stored = { version: 1, current: { version: 1, root: { kind: "tabs", id: "current", panels: ["a", "orphan-current"], active: "orphan-current" }, floating: [] }, selected: "Saved", layouts: { Saved: { version: 1, root: { kind: "tabs", id: "saved", panels: ["orphan-saved", "a"], active: "orphan-saved" }, floating: [] } } };
    await preferenceAdapter.write("tools-frontend:settings:unused:v1", 1, {});
    await preferenceAdapter.write("warn:layouts:default:main", 1, { library: JSON.stringify(stored) });
    const result = await loadLayoutLibrary({ appId: "warn", preferenceAdapter, reportUnknownPanels: true }, ["a"], initial);
    expect(result.library.current.root).toMatchObject({ kind: "tabs", panels: ["a"] });
    expect(result.library.layouts.Saved.root).toMatchObject({ kind: "tabs", panels: ["a"] });
    expect(result.error?.message).toBe("Some saved panels are unavailable and were restored to the current registration.");
    expect(result.error?.message).not.toContain("orphan");
  });

  it("keeps unknown panel recovery silent by default", async () => {
    const preferenceAdapter = createMemoryPreferenceAdapter();
    await preferenceAdapter.write("silent:layouts:default:main", 1, { library: JSON.stringify({ version: 1, current: { version: 1, root: { kind: "tabs", id: "current", panels: ["a", "orphan"], active: "orphan" }, floating: [] }, selected: "", layouts: {} }) });
    const result = await loadLayoutLibrary({ appId: "silent", preferenceAdapter }, ["a"], initial);
    expect(result.error).toBeUndefined();
  });

  it("returns defaults and an explicit error for a structurally corrupt saved layout", async () => {
    const preferenceAdapter = createMemoryPreferenceAdapter();
    await preferenceAdapter.write("corrupt:layouts:default:main", 1, { library: JSON.stringify({ version: 1, current: { version: 1, root: { kind: "tabs", id: "bad", panels: ["a", "a"], active: "a" }, floating: [] }, selected: "", layouts: {} }) });
    const result = await loadLayoutLibrary({ appId: "corrupt", preferenceAdapter, reportUnknownPanels: true }, ["a"], initial);
    expect(result.library).toEqual({ current: initial, selected: "", layouts: {} });
    expect(result.error?.message).toBe("Saved layouts contain an invalid layout.");
  });

  it.each([
    { label: "non-string", active: 1 },
    { label: "missing", active: undefined },
    { label: "unknown", active: "missing" },
  ])("returns defaults and an explicit error for a $label stored tab active value", async ({ active }) => {
    const preferenceAdapter = createMemoryPreferenceAdapter();
    const tabs: Record<string, unknown> = { kind: "tabs", id: "tabs", panels: ["a"] };
    if (active !== undefined) tabs.active = active;
    await preferenceAdapter.write(`active-${String(active)}:layouts:default:main`, 1, { library: JSON.stringify({ version: 1, current: { version: 1, root: tabs, floating: [] }, selected: "", layouts: {} }) });
    const result = await loadLayoutLibrary({ appId: `active-${String(active)}`, preferenceAdapter }, ["a"], initial);
    expect(result.library).toEqual({ current: initial, selected: "", layouts: {} });
    expect(result.error?.message).toBe("Saved layouts contain an invalid layout.");
  });
});
