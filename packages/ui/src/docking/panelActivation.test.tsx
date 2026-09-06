import { act, fireEvent, render, screen, within } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { DockWorkspace } from "./DockWorkspace";
import { activatePanel, type DockLayout } from "./model";
import type { DockingRegistration } from "./persistence";
import type { PreferenceAdapter, PreferenceReadResult } from "../settings";

const tabs: DockLayout = { version: 1, root: { kind: "tabs", id: "tools", panels: ["a", "b"], active: "a" }, floating: [] };
const panels = [{ id: "a", title: "Editor", content: <input aria-label="Draft" defaultValue="unsaved" /> }, { id: "b", title: "QA", content: <p>Checks</p> }];
function setup(defaultLayout = tabs, initialRegistration: DockingRegistration = { appId: "activation" }, registeredPanels = panels) {
  const changed = vi.fn();
  const props = { panels: registeredPanels, defaultLayout, actions: [], onLayoutChange: changed };
  const view = render(<DockWorkspace {...props} registration={initialRegistration} />);
  const request = (panelId: string, requestId: string | number) => view.rerender(<DockWorkspace {...props} registration={{ ...initialRegistration, panelActivation: { panelId, requestId } }} />);
  const panel = (id: string) => view.container.querySelector(`[data-dock-panel="${id}"]`) as HTMLElement;
  return { ...view, request, panel, changed };
}

describe("controlled panel activation", () => {
  it("activates a panel registered in the same render as its request", async () => {
    const changed = vi.fn();
    const props = { defaultLayout: tabs, actions: [], onLayoutChange: changed };
    const view = render(<DockWorkspace {...props} panels={[panels[0]]} registration={{ appId: "dynamic" }} />);
    await act(async () => {});
    const draft = screen.getByLabelText("Draft");
    view.rerender(<DockWorkspace {...props} panels={panels} registration={{ appId: "dynamic", panelActivation: { panelId: "b", requestId: 1 } }} />);
    const qa = view.container.querySelector('[data-dock-panel="b"]');
    expect(qa).not.toHaveAttribute("hidden");
    expect(qa).toHaveFocus();
    expect(changed.mock.lastCall?.[0]).toEqual(activatePanel(tabs, "b"));
    expect(screen.getByLabelText("Draft")).toBe(draft);
  });

  it("reveals and focuses an inactive owned tab without resetting layout or remounting content", async () => {
    const view = setup();
    await act(async () => {});
    const input = screen.getByLabelText("Draft");
    view.request("b", 1);
    expect(view.panel("b")).not.toHaveAttribute("hidden");
    expect(view.panel("b")).toHaveFocus();
    expect(view.changed.mock.lastCall?.[0]).toEqual(activatePanel(tabs, "b"));
    expect(screen.getByLabelText("Draft")).toBe(input);
  });

  it("allows normal tab switching and repeats activation only with a changed request", async () => {
    const view = setup();
    await act(async () => {});
    view.request("b", 1);
    fireEvent.click(within(view.panel("b")).getByRole("tab", { name: "Editor" }));
    view.request("b", 1);
    expect(view.panel("a")).not.toHaveAttribute("hidden");
    view.request("b", 2);
    expect(view.panel("b")).not.toHaveAttribute("hidden");
    expect(view.panel("b")).toHaveFocus();
  });

  it("activates a floated tab while preserving split ratios and floating geometry", async () => {
    const floating: DockLayout = { version: 1, root: { kind: "split", id: "split", axis: "horizontal", ratio: .37, first: { kind: "tabs", id: "c-tabs", panels: ["c"], active: "c" }, second: { kind: "tabs", id: "d-tabs", panels: ["d"], active: "d" } }, floating: [{ x: 71, y: 92, width: 500, height: 350, group: tabs.root as Extract<DockLayout["root"], { kind: "tabs" }> }] };
    const view = setup(floating, undefined, [...panels, { id: "c", title: "Library", content: <p>Files</p> }, { id: "d", title: "Inspector", content: <p>Properties</p> }]);
    await act(async () => {});
    view.request("b", 1);
    expect(view.panel("b")).toHaveAttribute("data-floating", "true");
    expect(view.panel("b")).not.toHaveAttribute("hidden");
    expect(view.panel("b")).toHaveFocus();
    expect(view.changed.mock.lastCall?.[0]).toEqual(activatePanel(floating, "b"));
  });

  it.each([{ ownedPanelIds: ["a"] }, { ownedPanelIds: [] }])("discards an unowned or pending request without replaying on ownership return ($ownedPanelIds)", async ({ ownedPanelIds }) => {
    let publish!: (ids: readonly string[]) => void;
    const detachPanel = vi.fn(async () => {});
    const windowHost = { ownedPanelIds, detachPanel, subscribeOwnedPanels: (listener: typeof publish) => { publish = listener; return () => {}; } };
    const view = setup(tabs, { appId: "ownership", windowHost });
    await act(async () => {});
    view.request("b", 1);
    expect(view.panel("b")).toHaveAttribute("hidden");
    expect(view.panel("b")).not.toHaveFocus();
    expect(detachPanel).not.toHaveBeenCalled();
    act(() => publish(["a", "b"]));
    expect(view.panel("b")).toHaveAttribute("hidden");
    view.request("b", 2);
    expect(view.panel("b")).not.toHaveAttribute("hidden");
  });

  it("refocuses an already active panel for a new request and ignores unknown IDs", async () => {
    const view = setup();
    await act(async () => {});
    view.request("a", "first");
    expect(view.panel("a")).toHaveFocus();
    act(() => screen.getByLabelText("Draft").focus());
    view.request("a", "first");
    expect(screen.getByLabelText("Draft")).toHaveFocus();
    view.request("a", "second");
    expect(view.panel("a")).toHaveFocus();
    view.changed.mockClear();
    view.request("unknown", "third");
    expect(view.changed).not.toHaveBeenCalled();
    expect(view.panel("a")).toHaveFocus();
  });

  it("applies the latest request after async saved-layout loading without discarding saved geometry", async () => {
    let resolve!: (value: PreferenceReadResult) => void;
    const preferenceAdapter: PreferenceAdapter = { read: () => new Promise((done) => { resolve = done; }), write: async () => ({ ok: true }) };
    const saved: DockLayout = { version: 1, root: null, floating: [{ x: 44, y: 66, width: 430, height: 320, group: tabs.root as Extract<DockLayout["root"], { kind: "tabs" }> }] };
    const view = setup(tabs, { appId: "saved", preferenceAdapter, panelActivation: { panelId: "a", requestId: 1 } });
    view.request("b", 2);
    await act(async () => resolve({ values: { library: JSON.stringify({ version: 1, current: saved, layouts: {}, selected: "" }) } }));
    expect(view.panel("b")).not.toHaveAttribute("hidden");
    expect(view.panel("b")).toHaveAttribute("data-floating", "true");
    expect(view.panel("b")).toHaveFocus();
    expect(view.changed.mock.lastCall?.[0]).toEqual(activatePanel(saved, "b"));
  });

  it("waits for a current second load before activating and preserves its restored library", async () => {
    const reads: Array<(value: PreferenceReadResult) => void> = [];
    const write = vi.fn(async () => ({ ok: true as const }));
    const preferenceAdapter: PreferenceAdapter = { read: () => new Promise((resolve) => { reads.push(resolve); }), write };
    const first: DockLayout = { version: 1, root: { kind: "tabs", id: "first", panels: ["a"], active: "a" }, floating: [] };
    const saved: DockLayout = { version: 1, root: null, floating: [{ x: 44, y: 66, width: 430, height: 320, group: { kind: "tabs", id: "saved", panels: ["a", "b"], active: "a" } }] };
    const view = render(<DockWorkspace panels={[panels[0]]} defaultLayout={tabs} actions={[]} registration={{ appId: "second-load", preferenceAdapter }} />);
    await act(async () => reads[0]({ values: { library: JSON.stringify({ version: 1, current: first, selected: "", layouts: {} }) } }));
    write.mockClear();
    // Re-registering panels reads them at resolve time without reloading; a new adapter identity starts the second load.
    const secondAdapter: PreferenceAdapter = { ...preferenceAdapter };
    view.rerender(<DockWorkspace panels={panels} defaultLayout={tabs} actions={[]} registration={{ appId: "second-load", preferenceAdapter: secondAdapter, panelActivation: { panelId: "b", requestId: 1 } }} />);
    expect(reads).toHaveLength(2);
    expect(write).not.toHaveBeenCalled();
    expect(view.container.querySelector('[data-dock-panel="b"]')).not.toHaveFocus();
    await act(async () => reads[1]({ values: { library: JSON.stringify({ version: 1, current: saved, selected: "Named", layouts: { Named: saved } }) } }));
    expect(view.container.querySelector('[data-dock-panel="b"]')).toHaveAttribute("data-floating", "true");
    expect(view.container.querySelector('[data-dock-panel="b"]')).toHaveFocus();
    expect(write).toHaveBeenCalledTimes(1);
    fireEvent.click(screen.getByRole("button", { name: /Layouts/ }));
    expect(screen.getByRole("option", { name: "Named" })).toBeInTheDocument();
  });

  it("retains a current-load unknown-panel warning while applying a second-load activation", async () => {
    const reads: Array<(value: PreferenceReadResult) => void> = [];
    const write = vi.fn(async () => ({ ok: true as const }));
    const preferenceAdapter: PreferenceAdapter = { read: () => new Promise((resolve) => { reads.push(resolve); }), write };
    const first: DockLayout = { version: 1, root: { kind: "tabs", id: "first", panels: ["a", "b"], active: "a" }, floating: [] };
    const savedWithUnknown: DockLayout = { version: 1, root: { kind: "tabs", id: "saved", panels: ["a", "b", "missing"], active: "a" }, floating: [] };
    const view = render(<DockWorkspace panels={panels} defaultLayout={tabs} actions={[]} registration={{ appId: "warning-reload", preferenceAdapter }} />);
    await act(async () => reads[0]({ values: { library: JSON.stringify({ version: 1, current: first, selected: "", layouts: {} }) } }));
    write.mockClear();
    const secondAdapter: PreferenceAdapter = { ...preferenceAdapter };
    view.rerender(<DockWorkspace panels={panels} defaultLayout={tabs} actions={[]} registration={{ appId: "warning-reload", preferenceAdapter: secondAdapter, reportUnknownPanels: true, panelActivation: { panelId: "b", requestId: 1 } }} />);
    expect(reads).toHaveLength(2);
    expect(write).not.toHaveBeenCalled();
    await act(async () => reads[1]({ values: { library: JSON.stringify({ version: 1, current: savedWithUnknown, selected: "", layouts: { Saved: savedWithUnknown } }) } }));
    expect(screen.getByRole("alert")).toHaveTextContent("Some saved panels are unavailable");
    expect(view.container.querySelector('[data-dock-panel="b"]')).toHaveFocus();
  });

  it("fences an activation observed in workspace A from workspace B and does not replay it on return", async () => {
    const reads: Array<(value: PreferenceReadResult) => void> = [];
    const write = vi.fn(async () => ({ ok: true as const }));
    const preferenceAdapter: PreferenceAdapter = { read: () => new Promise((resolve) => { reads.push(resolve); }), write };
    const activeA: DockLayout = { version: 1, root: { kind: "tabs", id: "a", panels: ["a", "b"], active: "a" }, floating: [] };
    const activeB: DockLayout = { version: 1, root: { kind: "tabs", id: "b", panels: ["a", "b"], active: "a" }, floating: [] };
    const view = render(<DockWorkspace panels={panels} defaultLayout={tabs} actions={[]} registration={{ appId: "scope-a", workspaceId: "A", preferenceAdapter, panelActivation: { panelId: "b", requestId: "same" } }} />);
    await act(async () => {});
    expect(reads).toHaveLength(1);
    view.rerender(<DockWorkspace panels={panels} defaultLayout={tabs} actions={[]} registration={{ appId: "scope-b", workspaceId: "B", preferenceAdapter, panelActivation: { panelId: "b", requestId: "same" } }} />);
    expect(reads).toHaveLength(2);
    write.mockClear();
    await act(async () => reads[1]({ values: { library: JSON.stringify({ version: 1, current: activeB, selected: "", layouts: {} }) } }));
    expect(view.container.querySelector('[data-dock-panel="b"]')).toHaveAttribute("hidden");
    expect(view.container.querySelector('[data-dock-panel="b"]')).not.toHaveFocus();
    expect(write).not.toHaveBeenCalled();
    await act(async () => reads[0]({ values: { library: JSON.stringify({ version: 1, current: activeA, selected: "", layouts: {} }) } }));
    expect(view.container.querySelector('[data-dock-panel="b"]')).toHaveAttribute("hidden");
    view.rerender(<DockWorkspace panels={panels} defaultLayout={tabs} actions={[]} registration={{ appId: "scope-b", workspaceId: "B", preferenceAdapter, panelActivation: { panelId: "b", requestId: "changed" } }} />);
    expect(view.container.querySelector('[data-dock-panel="b"]')).toHaveFocus();
    write.mockClear();
    view.rerender(<DockWorkspace panels={panels} defaultLayout={tabs} actions={[]} registration={{ appId: "scope-a", workspaceId: "A", preferenceAdapter, panelActivation: { panelId: "b", requestId: "changed" } }} />);
    expect(reads).toHaveLength(3);
    await act(async () => reads[2]({ values: { library: JSON.stringify({ version: 1, current: activeA, selected: "", layouts: {} }) } }));
    expect(view.container.querySelector('[data-dock-panel="b"]')).toHaveAttribute("hidden");
  });

  it("waits for authoritative ownership before deciding an activation", async () => {
    let publish!: (ids: readonly string[]) => void;
    const write = vi.fn(async () => ({ ok: true as const }));
    const windowHost = { ownedPanelIds: undefined, detachPanel: vi.fn(async () => {}), subscribeOwnedPanels: (listener: typeof publish) => { publish = listener; return () => {}; } };
    const view = setup(tabs, { appId: "authoritative", windowHost, preferenceAdapter: { read: async () => ({ values: {} }), write }, panelActivation: { panelId: "b", requestId: 1 } }, panels);
    await act(async () => {});
    expect(view.panel("b")).toHaveAttribute("hidden");
    expect(view.panel("b")).not.toHaveFocus();
    expect(write).not.toHaveBeenCalled();
    act(() => publish(["a"]));
    expect(view.panel("b")).toHaveAttribute("hidden");
    act(() => publish(["a", "b"]));
    expect(view.panel("b")).toHaveAttribute("hidden");
  });

  it("activates only when the first authoritative ownership snapshot includes the target", async () => {
    let publish!: (ids: readonly string[]) => void;
    const windowHost = { ownedPanelIds: undefined, detachPanel: vi.fn(async () => {}), subscribeOwnedPanels: (listener: typeof publish) => { publish = listener; return () => {}; } };
    const view = setup(tabs, { appId: "authoritative-includes", windowHost, panelActivation: { panelId: "b", requestId: 1 } });
    await act(async () => {});
    expect(view.panel("b")).toHaveAttribute("hidden");
    act(() => publish(["a", "b"]));
    expect(view.panel("b")).not.toHaveAttribute("hidden");
    expect(view.panel("b")).toHaveFocus();
  });

  it("gives a simultaneous command precedence over convenience activation and does not suppress later convenience requests", async () => {
    const onCommandResult = vi.fn();
    const view = render(<DockWorkspace panels={panels} defaultLayout={tabs} actions={[]} registration={{ appId: "precedence", panelActivation: { panelId: "b", requestId: 1 } }} command={{ requestId: "command-1", kind: "activate", panelId: "a" }} onCommandResult={onCommandResult} />);
    await act(async () => {});
    expect(view.container.querySelector('[data-dock-panel="b"]')).toHaveAttribute("hidden");
    expect(view.container.querySelector('[data-dock-panel="b"]')).not.toHaveFocus();
    expect(onCommandResult).toHaveBeenCalledWith({ requestId: "command-1", status: "applied" });
    view.rerender(<DockWorkspace panels={panels} defaultLayout={tabs} actions={[]} registration={{ appId: "precedence", panelActivation: { panelId: "b", requestId: 2 } }} command={{ requestId: "command-1", kind: "activate", panelId: "a" }} onCommandResult={onCommandResult} />);
    expect(view.container.querySelector('[data-dock-panel="b"]')).toHaveFocus();
  });

  it("gives a readiness-delayed reset precedence over convenience activation", async () => {
    let resolve!: (value: PreferenceReadResult) => void;
    const preferenceAdapter: PreferenceAdapter = { read: () => new Promise((done) => { resolve = done; }), write: vi.fn(async () => ({ ok: true as const })) };
    const onCommandResult = vi.fn();
    const view = render(<DockWorkspace panels={panels} defaultLayout={tabs} actions={[]} registration={{ appId: "delayed-precedence", preferenceAdapter, panelActivation: { panelId: "b", requestId: 1 } }} command={{ requestId: "reset-1", kind: "reset" }} onCommandResult={onCommandResult} />);
    await act(async () => resolve({ values: {} }));
    expect(onCommandResult).toHaveBeenCalledWith({ requestId: "reset-1", status: "applied" });
    expect(view.container.querySelector('[data-dock-panel="b"]')).toHaveAttribute("hidden");
    expect(view.container.querySelector('[data-dock-panel="b"]')).not.toHaveFocus();
  });
});
