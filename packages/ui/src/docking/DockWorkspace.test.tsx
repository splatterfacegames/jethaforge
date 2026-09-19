import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { StrictMode, useEffect } from "react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { DockWorkspace } from "./DockWorkspace";
import { panelIds, type DockLayout } from "./model";
import { createMemoryPreferenceAdapter } from "../settings";
<<<<<<< HEAD
import { saveLayoutLibrary } from "./persistence";
import { readFileSync } from "node:fs";

const dockingCss = readFileSync("packages/ui/src/docking/docking.css", "utf8");
=======
import { layoutPreferenceNamespace, saveLayoutLibrary } from "./persistence";
>>>>>>> origin/main

const layout: DockLayout = { version: 1, root: { kind: "split", id: "split", axis: "horizontal", ratio: .5, first: { kind: "tabs", id: "a-tabs", panels: ["a"], active: "a" }, second: { kind: "tabs", id: "b-tabs", panels: ["b"], active: "b" } }, floating: [] };
const singlePanelLayout: DockLayout = { version: 1, root: { kind: "tabs", id: "a-tabs", panels: ["a"], active: "a" }, floating: [] };
const tabbedLayout: DockLayout = { version: 1, root: { kind: "tabs", id: "tabs", panels: ["a", "b"], active: "a" }, floating: [] };
const savedGeometryLayout: DockLayout = { version: 1, root: { kind: "split", id: "saved-split", axis: "horizontal", ratio: .37, first: { kind: "tabs", id: "saved-left", panels: ["a"], active: "a" }, second: { kind: "tabs", id: "saved-right", panels: ["b"], active: "b" } }, floating: [{ x: 42, y: 56, width: 312, height: 208, group: { kind: "tabs", id: "saved-float", panels: ["c"], active: "c" } }] };
const multiPanelLayout: DockLayout = { version: 1, root: { kind: "split", id: "main-split", axis: "horizontal", ratio: .37, first: { kind: "tabs", id: "left-tabs", panels: ["one", "two"], active: "one" }, second: { kind: "tabs", id: "right-tabs", panels: ["three"], active: "three" } }, floating: [{ x: 40, y: 50, width: 320, height: 220, group: { kind: "tabs", id: "float-tabs", panels: ["four"], active: "four" } }] };
const callbacks: Array<() => void> = [];
afterEach(() => { vi.useRealTimers(); vi.unstubAllGlobals(); });
function setup(extra = {}) {
  const action = vi.fn();
  const changed = vi.fn();
  const view = render(<DockWorkspace panels={[{ id: "a", title: "Canvas", viewport: true, content: <input aria-label="Editor field" /> }, { id: "b", title: "Inspector", content: <p>Properties</p> }]} defaultLayout={layout} actions={[{ id: "save", label: "Save", onInvoke: action }]} menus={[{ id: "file", label: "File", items: [{ id: "save", actionId: "save" }] }]} onLayoutChange={changed} {...extra} />);
  const canvas = view.container.querySelector('[data-dock-panel="a"]') as HTMLElement;
  fireEvent.pointerMove(canvas, { clientX: 100, clientY: 100 });
  return { ...view, canvas, action, changed };
}
describe("DockWorkspace", () => {
  it("preserves session geometry and named layouts when registrations change", async () => {
    const registration = { appId: "session-registration" };
    const firstPanels = [{ id: "a", title: "A", content: <span>a content</span> }, { id: "b", title: "B", content: <span>b content</span> }];
    const view = render(<DockWorkspace panels={firstPanels} defaultLayout={layout} registration={registration} actions={[]} />);
    await act(async () => {});
    const separator = screen.getByRole("separator", { name: "Resize columns" });
    fireEvent.keyDown(separator, { key: "ArrowRight" });
    const resized = Number(separator.getAttribute("aria-valuenow"));
    expect(resized).toBeGreaterThan(50);
    fireEvent.click(screen.getByRole("button", { name: "Layouts" }));
    fireEvent.change(screen.getByLabelText("Layout name"), { target: { value: "Saved" } });
    fireEvent.click(screen.getByRole("button", { name: "Save layout" }));
    expect(screen.getByRole("button", { name: "Layouts · Saved" })).toBeInTheDocument();

    view.rerender(<DockWorkspace panels={[...firstPanels, { id: "c", title: "C", content: <span>c content</span> }]} defaultLayout={layout} registration={registration} actions={[]} />);
    await act(async () => {});
    expect(screen.getByRole("button", { name: "Layouts · Saved" })).toBeInTheDocument();
    expect(screen.getByRole("option", { name: "Saved" })).toBeInTheDocument();
    expect(Number(screen.getByRole("separator", { name: "Resize columns" }).getAttribute("aria-valuenow"))).toBe(resized);
  });

  it("normalizes a newly registered panel before applying a same-render activation", async () => {
    const onCommandResult = vi.fn();
    const view = render(<DockWorkspace panels={[{ id: "a", title: "A", content: <span>a content</span> }]} defaultLayout={singlePanelLayout} actions={[]} onCommandResult={onCommandResult} />);
    const existingContent = screen.getByText("a content");
    view.rerender(<DockWorkspace panels={[{ id: "a", title: "A", content: <span>a content</span> }, { id: "b", title: "B", content: <span>b content</span> }]} defaultLayout={singlePanelLayout} actions={[]} command={{ requestId: "same-render-b", kind: "activate", panelId: "b" }} onCommandResult={onCommandResult} />);
    await waitFor(() => expect(onCommandResult).toHaveBeenCalledWith({ requestId: "same-render-b", status: "applied" }));
    expect(onCommandResult).toHaveBeenCalledTimes(1);
    expect(view.container.querySelector('[data-dock-panel="b"]')).not.toHaveAttribute("hidden");
    expect(view.container.querySelector('[data-dock-panel="a"]')).toHaveAttribute("hidden");
    expect(screen.getByText("a content")).toBe(existingContent);
  });

  it("applies one initial command across root StrictMode persistence effect replay", async () => {
    const reads: Array<(value: { values: Record<string, string> }) => void> = [];
    const preferenceAdapter = { read: vi.fn((namespace: string) => namespace.includes(":layouts:") ? new Promise<{ values: Record<string, string> }>((resolve) => reads.push(resolve)) : Promise.resolve({ values: {} })), write: vi.fn(async () => ({ ok: true as const })) };
    const onCommandResult = vi.fn();
    const panels = [{ id: "a", title: "A", content: <span>a content</span> }, { id: "b", title: "B", content: <span>b content</span> }];
    render(<StrictMode><DockWorkspace panels={panels} defaultLayout={tabbedLayout} actions={[]} registration={{ appId: "strict-command", preferenceAdapter }} command={{ requestId: "strict-b", kind: "activate", panelId: "b" }} onCommandResult={onCommandResult} /></StrictMode>);
    await waitFor(() => expect(reads).toHaveLength(2));
    const staleLayout: DockLayout = { version: 1, root: { kind: "tabs", id: "stale-tabs", panels: ["a", "b"], active: "b" }, floating: [] };
    const currentLayout = tabbedLayout;
    await act(async () => {
      reads[0]({ values: { library: JSON.stringify({ version: 1, current: staleLayout, selected: "", layouts: {} }) } });
      reads[1]({ values: { library: JSON.stringify({ version: 1, current: currentLayout, selected: "", layouts: {} }) } });
    });
    await waitFor(() => expect(onCommandResult).toHaveBeenCalledTimes(1));
    expect(onCommandResult).toHaveBeenCalledWith({ requestId: "strict-b", status: "applied" });
    expect(document.querySelector('[data-dock-panel="b"]')).not.toHaveAttribute("hidden");
    expect(document.querySelector('[data-dock-panel="a"]')).toHaveAttribute("hidden");
  });

  it("supersedes a removed-panel request and applies the new registration during a delayed load", async () => {
    const reads: Array<(value: { values: Record<string, string> }) => void> = [];
    const preferenceAdapter = { read: vi.fn((namespace: string) => namespace.includes(":layouts:") ? new Promise<{ values: Record<string, string> }>((resolve) => reads.push(resolve)) : Promise.resolve({ values: {} })), write: vi.fn(async () => ({ ok: true as const })) };
    const onCommandResult = vi.fn();
    const initialPanels = [{ id: "a", title: "A", content: <span>a content</span> }, { id: "b", title: "B", content: <span>b content</span> }];
    const view = render(<DockWorkspace panels={initialPanels} defaultLayout={tabbedLayout} actions={[]} registration={{ appId: "delayed-registration", preferenceAdapter }} command={{ requestId: "removed-b", kind: "activate", panelId: "b" }} onCommandResult={onCommandResult} />);
    await waitFor(() => expect(reads).toHaveLength(1));
    view.rerender(<DockWorkspace panels={[{ id: "a", title: "A", content: <span>a content</span> }, { id: "c", title: "C", content: <span>c content</span> }]} defaultLayout={tabbedLayout} actions={[]} registration={{ appId: "delayed-registration", preferenceAdapter }} command={{ requestId: "new-c", kind: "activate", panelId: "c" }} onCommandResult={onCommandResult} />);
    expect(reads).toHaveLength(1);
    expect(onCommandResult).toHaveBeenCalledWith({ requestId: "removed-b", status: "superseded" });
    const savedLayout: DockLayout = { version: 1, root: { kind: "tabs", id: "saved-tabs", panels: ["a", "b"], active: "a" }, floating: [] };
    await act(async () => {
      for (const resolve of reads) resolve({ values: { library: JSON.stringify({ version: 1, current: savedLayout, selected: "", layouts: {} }) } });
    });
    await waitFor(() => expect(onCommandResult).toHaveBeenCalledWith({ requestId: "new-c", status: "applied" }));
    expect(onCommandResult).toHaveBeenCalledTimes(2);
    expect(view.container.querySelector('[data-dock-panel="b"]')).toBeNull();
    expect(view.container.querySelector('[data-dock-panel="c"]')).not.toHaveAttribute("hidden");
    expect(view.container.querySelector('[data-dock-panel="a"]')).toHaveAttribute("hidden");
  });

  it("retains named split and floating geometry when a panel is removed and re-registered", async () => {
    const preferenceAdapter = createMemoryPreferenceAdapter();
    const write = vi.spyOn(preferenceAdapter, "write");
    const registration = { appId: "named-geometry", preferenceAdapter };
    const panels = [
      { id: "a", title: "A", content: <span>a content</span> },
      { id: "b", title: "B", content: <span>b content</span> },
      { id: "c", title: "C", content: <span>c content</span> },
    ];
    const view = render(<DockWorkspace panels={panels} defaultLayout={savedGeometryLayout} registration={registration} actions={[]} />);
    await act(async () => {});
    const existingContent = screen.getByText("a content");
    fireEvent.click(screen.getByRole("button", { name: "Layouts" }));
    fireEvent.change(screen.getByLabelText("Layout name"), { target: { value: "Saved" } });
    fireEvent.click(screen.getByRole("button", { name: "Save layout" }));
    await waitFor(() => expect(write).toHaveBeenCalledTimes(1));
    const writesAfterSave = write.mock.calls.length;

    view.rerender(<DockWorkspace panels={[panels[0], panels[2]]} defaultLayout={savedGeometryLayout} registration={registration} actions={[]} />);
    await act(async () => {});
    view.rerender(<DockWorkspace panels={panels} defaultLayout={savedGeometryLayout} registration={registration} actions={[]} />);
    await act(async () => {});
    expect(write).toHaveBeenCalledTimes(writesAfterSave);

    fireEvent.change(screen.getByLabelText("Saved layout"), { target: { value: "Saved" } });
    expect(screen.getByRole("button", { name: "Layouts · Saved" })).toBeInTheDocument();
    expect(screen.getByRole("separator", { name: "Resize columns" })).toHaveAttribute("aria-valuenow", "37");
    expect(view.container.querySelector('[data-dock-panel="c"]')).toHaveStyle({ left: "42px", top: "56px", width: "312px", height: "208px" });
    expect(view.container.querySelector('[data-dock-panel="c"]')).toHaveAttribute("data-floating", "true");
    expect(view.container.querySelector('[data-dock-panel="b"]')).not.toHaveAttribute("hidden");
    expect(screen.getByText("a content")).toBe(existingContent);
    await waitFor(() => expect(write).toHaveBeenCalledTimes(writesAfterSave + 1));
  });

  it("normalizes a delayed stored layout with newly registered panels after the read", async () => {
    const reads: Array<(value: { values: Record<string, string> }) => void> = [];
    const preferenceAdapter = { read: vi.fn((namespace: string) => namespace.includes(":layouts:") ? new Promise<{ values: Record<string, string> }>((resolve) => reads.push(resolve)) : Promise.resolve({ values: {} })), write: vi.fn(async () => ({ ok: true as const })) };
    const registration = { appId: "delayed-geometry", preferenceAdapter };
    const onCommandResult = vi.fn();
    const panelsA = [{ id: "a", title: "A", content: <span>a content</span> }];
    const panelsAB = [...panelsA, { id: "b", title: "B", content: <span>b content</span> }];
    const storedLayout: DockLayout = { version: 1, root: { kind: "split", id: "stored-split", axis: "horizontal", ratio: .37, first: { kind: "tabs", id: "stored-left", panels: ["a"], active: "a" }, second: { kind: "tabs", id: "stored-right", panels: ["b"], active: "b" } }, floating: [] };
    const view = render(<DockWorkspace panels={panelsA} defaultLayout={singlePanelLayout} registration={registration} actions={[]} />);
    await waitFor(() => expect(reads).toHaveLength(1));
    view.rerender(<DockWorkspace panels={panelsAB} defaultLayout={singlePanelLayout} registration={registration} actions={[]} command={{ requestId: "delayed-b", kind: "activate", panelId: "b" }} onCommandResult={onCommandResult} />);
    expect(reads).toHaveLength(1);
    await act(async () => {
      for (const resolve of reads) resolve({ values: { library: JSON.stringify({ version: 1, current: storedLayout, selected: "Saved", layouts: { Saved: storedLayout } }) } });
    });
    await waitFor(() => expect(onCommandResult).toHaveBeenCalledWith({ requestId: "delayed-b", status: "applied" }));
    expect(onCommandResult).toHaveBeenCalledTimes(1);
    expect(view.container.querySelector('[data-dock-panel="b"]')).not.toHaveAttribute("hidden");
    expect(view.container.querySelector('[data-dock-panel="a"]')).not.toHaveAttribute("hidden");
    expect(screen.getByRole("separator", { name: "Resize columns" })).toHaveAttribute("aria-valuenow", "37");
    fireEvent.click(screen.getByRole("button", { name: "Layouts · Saved" }));
    fireEvent.change(screen.getByLabelText("Saved layout"), { target: { value: "Saved" } });
    expect(screen.getByRole("button", { name: "Layouts · Saved" })).toBeInTheDocument();
    expect(screen.getByRole("separator", { name: "Resize columns" })).toHaveAttribute("aria-valuenow", "37");
  });

  it("applies an external activation command once and reports its result without moving focus", async () => {
    const onCommandResult = vi.fn();
    const view = render(<DockWorkspace panels={[{ id: "a", title: "A", content: <span>a content</span> }, { id: "b", title: "B", content: <span>b content</span> }]} defaultLayout={tabbedLayout} actions={[]} onCommandResult={onCommandResult} />);
    const active = view.container.querySelector('[data-dock-panel="a"]') as HTMLElement;
    active.focus();
    expect(view.container.querySelector('[data-dock-panel="b"]')).toHaveAttribute("hidden");
    view.rerender(<DockWorkspace panels={[{ id: "a", title: "A", content: <span>a content</span> }, { id: "b", title: "B", content: <span>b content</span> }]} defaultLayout={tabbedLayout} actions={[]} command={{ requestId: "nav-1", kind: "activate", panelId: "b" }} onCommandResult={onCommandResult} />);
    await waitFor(() => expect(view.container.querySelector('[data-dock-panel="b"]')).not.toHaveAttribute("hidden"));
    expect(onCommandResult).toHaveBeenCalledWith({ requestId: "nav-1", status: "applied" });
    expect(document.activeElement).toBe(active);
    view.rerender(<DockWorkspace panels={[{ id: "a", title: "A", content: <span>a content</span> }, { id: "b", title: "B", content: <span>b content</span> }]} defaultLayout={tabbedLayout} actions={[]} command={{ requestId: "nav-1", kind: "activate", panelId: "b" }} onCommandResult={onCommandResult} />);
    expect(onCommandResult).toHaveBeenCalledTimes(1);
    view.rerender(<DockWorkspace panels={[{ id: "a", title: "A", content: <span>a content</span> }, { id: "b", title: "B", content: <span>b content</span> }]} defaultLayout={tabbedLayout} actions={[]} command={{ requestId: "nav-2", kind: "activate", panelId: "a" }} onCommandResult={onCommandResult} />);
    await waitFor(() => expect(view.container.querySelector('[data-dock-panel="a"]')).not.toHaveAttribute("hidden"));
    expect(onCommandResult).toHaveBeenLastCalledWith({ requestId: "nav-2", status: "applied" });
  });

  it("rejects invalid and unowned activation commands without revealing a panel", async () => {
    const onCommandResult = vi.fn();
    const windowHost = { ownedPanelIds: ["a"], detachPanel: async () => {} };
    const view = render(<DockWorkspace panels={[{ id: "a", title: "A", content: <span>a content</span> }, { id: "b", title: "B", content: <span>b content</span> }]} defaultLayout={tabbedLayout} actions={[]} registration={{ appId: "command-validation", windowHost }} command={{ requestId: "nav unknown", kind: "activate", panelId: "b" }} onCommandResult={onCommandResult} />);
    await waitFor(() => expect(onCommandResult).toHaveBeenCalledWith({ requestId: "nav unknown", status: "rejected", error: "Panel is not owned by this workspace." }));
    expect(view.container.querySelector('[data-dock-panel="b"]')).toHaveAttribute("hidden");
    view.rerender(<DockWorkspace panels={[{ id: "a", title: "A", content: <span>a content</span> }, { id: "b", title: "B", content: <span>b content</span> }]} defaultLayout={tabbedLayout} actions={[]} command={{ requestId: "", kind: "reset" }} onCommandResult={onCommandResult} registration={{ appId: "command-validation", windowHost }} />);
    await waitFor(() => expect(onCommandResult).toHaveBeenLastCalledWith({ requestId: "", status: "rejected", error: "Invalid request ID." }));
  });

  it("supersedes an older pending command and lets the newest command win after storage load", async () => {
    let release!: (value: { values: Record<string, string> }) => void;
    const read = vi.fn((namespace: string) => namespace.includes(":layouts:") ? new Promise<{ values: Record<string, string> }>((resolve) => { release = resolve; }) : Promise.resolve({ values: {} }));
    const preferenceAdapter = { read, write: vi.fn(async () => ({ ok: true as const })) };
    const onCommandResult = vi.fn();
    const view = render(<DockWorkspace panels={[{ id: "a", title: "A", content: <span>a content</span> }, { id: "b", title: "B", content: <span>b content</span> }]} defaultLayout={tabbedLayout} actions={[]} registration={{ appId: "delayed-command", preferenceAdapter }} command={{ requestId: "nav-old", kind: "activate", panelId: "b" }} onCommandResult={onCommandResult} />);
    view.rerender(<DockWorkspace panels={[{ id: "a", title: "A", content: <span>a content</span> }, { id: "b", title: "B", content: <span>b content</span> }]} defaultLayout={tabbedLayout} actions={[]} registration={{ appId: "delayed-command", preferenceAdapter }} command={{ requestId: "nav-new", kind: "activate", panelId: "a" }} onCommandResult={onCommandResult} />);
    const savedActiveB: DockLayout = { version: 1, root: { kind: "tabs", id: "tabs", panels: ["a", "b"], active: "b" }, floating: [] };
    await act(async () => release({ values: { library: JSON.stringify({ version: 1, current: savedActiveB, selected: "", layouts: {} }) } }));
    await waitFor(() => expect(onCommandResult).toHaveBeenCalledWith({ requestId: "nav-old", status: "superseded" }));
    expect(onCommandResult).toHaveBeenCalledWith({ requestId: "nav-new", status: "applied" });
    expect(view.container.querySelector('[data-dock-panel="a"]')).not.toHaveAttribute("hidden");
    expect(view.container.querySelector('[data-dock-panel="b"]')).toHaveAttribute("hidden");
  });

  it("supersedes a pending command before rejecting an invalid replacement", async () => {
    let release!: (value: { values: Record<string, string> }) => void;
    const preferenceAdapter = { read: vi.fn((namespace: string) => namespace.includes(":layouts:") ? new Promise<{ values: Record<string, string> }>((resolve) => { release = resolve; }) : Promise.resolve({ values: {} })), write: vi.fn(async () => ({ ok: true as const })) };
    const onCommandResult = vi.fn();
    const panels = [{ id: "a", title: "A", content: <span>a content</span> }, { id: "b", title: "B", content: <span>b content</span> }];
    const view = render(<DockWorkspace panels={panels} defaultLayout={tabbedLayout} actions={[]} registration={{ appId: "delayed-invalid-replacement", preferenceAdapter }} command={{ requestId: "nav-old", kind: "activate", panelId: "b" }} onCommandResult={onCommandResult} />);
    await waitFor(() => expect(preferenceAdapter.read).toHaveBeenCalled());
    view.rerender(<DockWorkspace panels={panels} defaultLayout={tabbedLayout} actions={[]} registration={{ appId: "delayed-invalid-replacement", preferenceAdapter }} command={{ requestId: "", kind: "activate", panelId: "b" }} onCommandResult={onCommandResult} />);
    const savedActiveA: DockLayout = { version: 1, root: { kind: "tabs", id: "tabs", panels: ["a", "b"], active: "a" }, floating: [] };
    await act(async () => release({ values: { library: JSON.stringify({ version: 1, current: savedActiveA, selected: "", layouts: {} }) } }));
    await waitFor(() => expect(onCommandResult).toHaveBeenCalledWith({ requestId: "nav-old", status: "superseded" }));
    expect(onCommandResult).toHaveBeenCalledWith({ requestId: "", status: "rejected", error: "Invalid request ID." });
    expect(onCommandResult).not.toHaveBeenCalledWith({ requestId: "nav-old", status: "applied" });
    expect(view.container.querySelector('[data-dock-panel="a"]')).not.toHaveAttribute("hidden");
    expect(view.container.querySelector('[data-dock-panel="b"]')).toHaveAttribute("hidden");
  });

  it("does not carry a command observed in workspace A into workspace B", async () => {
    const pending: Array<(value: { values: Record<string, string> }) => void> = [];
    const preferenceAdapter = { read: vi.fn((namespace: string) => namespace.includes(":layouts:") ? new Promise<{ values: Record<string, string> }>((resolve) => pending.push(resolve)) : Promise.resolve({ values: {} })), write: vi.fn(async () => ({ ok: true as const })) };
    const onCommandResult = vi.fn();
    const view = render(<DockWorkspace panels={[{ id: "a", title: "A", content: <span>a content</span> }, { id: "b", title: "B", content: <span>b content</span> }]} defaultLayout={tabbedLayout} actions={[]} registration={{ appId: "scope-a", preferenceAdapter }} command={{ requestId: "scope-command", kind: "activate", panelId: "b" }} onCommandResult={onCommandResult} />);
    await waitFor(() => expect(pending).toHaveLength(1));
    view.rerender(<DockWorkspace panels={[{ id: "a", title: "A", content: <span>a content</span> }, { id: "b", title: "B", content: <span>b content</span> }]} defaultLayout={tabbedLayout} actions={[]} registration={{ appId: "scope-b", preferenceAdapter }} command={{ requestId: "scope-command", kind: "activate", panelId: "b" }} onCommandResult={onCommandResult} />);
    await waitFor(() => expect(pending).toHaveLength(2));
    const savedA: DockLayout = { version: 1, root: { kind: "tabs", id: "tabs", panels: ["a", "b"], active: "a" }, floating: [] };
    await act(async () => {
      pending[1]({ values: { library: JSON.stringify({ version: 1, current: savedA, selected: "", layouts: {} }) } });
      pending[0]({ values: { library: JSON.stringify({ version: 1, current: tabbedLayout, selected: "", layouts: {} }) } });
    });
    await waitFor(() => expect(onCommandResult).toHaveBeenCalledWith({ requestId: "scope-command", status: "superseded" }));
    expect(onCommandResult).not.toHaveBeenCalledWith({ requestId: "scope-command", status: "applied" });
    expect(view.container.querySelector('[data-dock-panel="a"]')).not.toHaveAttribute("hidden");
    expect(view.container.querySelector('[data-dock-panel="b"]')).toHaveAttribute("hidden");
  });

  it("activates a real split-and-tabs layout without changing geometry, floats, saved layouts, or content identity", async () => {
    let mounts = 0;
    function StatefulPane({ id }: { id: string }) { useEffect(() => { mounts++; }, []); return <span>{id} content</span>; }
    const preferenceAdapter = createMemoryPreferenceAdapter();
    const namedFloat: DockLayout = { version: 1, root: { kind: "tabs", id: "main-tabs", panels: ["one", "two", "three"], active: "one" }, floating: [{ x: 12, y: 18, width: 260, height: 180, group: { kind: "tabs", id: "saved-float", panels: ["four"], active: "four" } }] };
    await saveLayoutLibrary({ appId: "multi-command", preferenceAdapter }, { current: multiPanelLayout, selected: "Floating", layouts: { Floating: namedFloat } });
    const onCommandResult = vi.fn(), changed = vi.fn();
    const panels = ["one", "two", "three", "four"].map((id) => ({ id, title: id, content: <StatefulPane id={id} /> }));
    const view = render(<DockWorkspace panels={panels} defaultLayout={multiPanelLayout} actions={[]} registration={{ appId: "multi-command", preferenceAdapter }} command={{ requestId: "multi-activate", kind: "activate", panelId: "two" }} onCommandResult={onCommandResult} onLayoutChange={changed} />);
    await waitFor(() => expect(onCommandResult).toHaveBeenCalledWith({ requestId: "multi-activate", status: "applied" }));
    expect(view.container.querySelector('[data-dock-panel="two"]')).not.toHaveAttribute("hidden");
    expect(view.container.querySelector('[data-dock-panel="one"]')).toHaveAttribute("hidden");
    const layoutResult = changed.mock.calls.at(-1)?.[0] as DockLayout;
    expect(layoutResult.root).toMatchObject({ kind: "split", id: "main-split", ratio: .37 });
    expect(layoutResult.floating).toHaveLength(1);
    expect(screen.queryByRole("option", { name: "Floating" })).not.toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: /Layouts/ }));
    expect(screen.getByRole("option", { name: "Floating" })).toBeInTheDocument();
    expect(mounts).toBe(4);
    const two = screen.getByText("two content");
    view.rerender(<DockWorkspace panels={panels} defaultLayout={multiPanelLayout} actions={[]} registration={{ appId: "multi-command", preferenceAdapter }} command={{ requestId: "multi-activate", kind: "activate", panelId: "two" }} onCommandResult={onCommandResult} onLayoutChange={changed} />);
    expect(screen.getByText("two content")).toBe(two);
    expect(onCommandResult).toHaveBeenCalledTimes(1);
  });

  it("rejects an activation command for an unregistered panel", async () => {
    const onCommandResult = vi.fn();
    render(<DockWorkspace panels={[{ id: "a", title: "A", content: <span>a content</span> }]} defaultLayout={{ version: 1, root: { kind: "tabs", id: "a-tabs", panels: ["a"], active: "a" }, floating: [] }} actions={[]} command={{ requestId: "unknown-panel", kind: "activate", panelId: "missing" }} onCommandResult={onCommandResult} />);
    await waitFor(() => expect(onCommandResult).toHaveBeenCalledWith({ requestId: "unknown-panel", status: "rejected", error: "Panel is not registered." }));
  });

  it("resets through the command while preserving named layouts", async () => {
    const preferenceAdapter = createMemoryPreferenceAdapter();
    const onCommandResult = vi.fn();
    const view = render(<DockWorkspace panels={[{ id: "a", title: "A", content: <span>a content</span> }, { id: "b", title: "B", content: <span>b content</span> }]} defaultLayout={tabbedLayout} actions={[]} registration={{ appId: "reset-command", preferenceAdapter }} onCommandResult={onCommandResult} />);
    await act(async () => {});
    fireEvent.click(screen.getByRole("button", { name: "Layouts" }));
    fireEvent.change(screen.getByLabelText("Layout name"), { target: { value: "Saved" } });
    fireEvent.click(screen.getByRole("button", { name: "Save layout" }));
    view.rerender(<DockWorkspace panels={[{ id: "a", title: "A", content: <span>a content</span> }, { id: "b", title: "B", content: <span>b content</span> }]} defaultLayout={tabbedLayout} actions={[]} registration={{ appId: "reset-command", preferenceAdapter }} command={{ requestId: "reset-1", kind: "reset" }} onCommandResult={onCommandResult} />);
    await waitFor(() => expect(onCommandResult).toHaveBeenCalledWith({ requestId: "reset-1", status: "applied" }));
    expect(screen.getByRole("option", { name: "Saved" })).toBeInTheDocument();
  });

  it("fences a stale workspace load when the registration changes", async () => {
    const pending: Array<(value: { values: Record<string, string> }) => void> = [];
    const preferenceAdapter = { read: vi.fn((namespace: string) => namespace.includes(":layouts:") ? new Promise<{ values: Record<string, string> }>((resolve) => pending.push(resolve)) : Promise.resolve({ values: {} })), write: vi.fn(async () => ({ ok: true as const })) };
    const view = render(<DockWorkspace panels={[{ id: "a", title: "A", content: <span>a content</span> }, { id: "b", title: "B", content: <span>b content</span> }]} defaultLayout={tabbedLayout} actions={[]} registration={{ appId: "workspace-a", preferenceAdapter }} />);
    await waitFor(() => expect(pending).toHaveLength(1));
    view.rerender(<DockWorkspace panels={[{ id: "a", title: "A", content: <span>a content</span> }, { id: "b", title: "B", content: <span>b content</span> }]} defaultLayout={tabbedLayout} actions={[]} registration={{ appId: "workspace-b", preferenceAdapter }} />);
    await waitFor(() => expect(pending).toHaveLength(2));
    const savedB: DockLayout = { version: 1, root: { kind: "tabs", id: "tabs", panels: ["a", "b"], active: "b" }, floating: [] };
    const savedA: DockLayout = { version: 1, root: { kind: "tabs", id: "tabs", panels: ["a", "b"], active: "a" }, floating: [] };
    await act(async () => {
      pending[0]({ values: { library: JSON.stringify({ version: 1, current: savedB, selected: "", layouts: {} }) } });
      pending[1]({ values: { library: JSON.stringify({ version: 1, current: savedA, selected: "", layouts: {} }) } });
    });
    await waitFor(() => expect(view.container.querySelector('[data-dock-panel="a"]')).not.toHaveAttribute("hidden"));
    expect(view.container.querySelector('[data-dock-panel="b"]')).toHaveAttribute("hidden");
  });
  it("maximizes on Space tap and restores the exact layout without remounting a pane", () => {
    let mounts = 0;
    function Pane() { useEffect(() => { mounts++; }, []); return <p>Persistent renderer</p>; }
    const { canvas, changed } = setup({ panels: [{ id: "a", title: "Canvas", viewport: true, content: <Pane /> }, { id: "b", title: "Inspector", content: <p>Properties</p> }] });
    const renderer = screen.getByText("Persistent renderer");
    fireEvent.keyDown(document, { code: "Space", key: " " });
    fireEvent.keyUp(document, { code: "Space", key: " " });
    expect(canvas).toHaveAttribute("data-maximized", "true");
    fireEvent.keyDown(document, { code: "Space", key: " " });
    fireEvent.keyUp(document, { code: "Space", key: " " });
    expect(canvas).toHaveAttribute("data-maximized", "false");
    expect(screen.getByText("Persistent renderer")).toBe(renderer);
    expect(mounts).toBe(1);
    expect(changed).not.toHaveBeenCalled();
  });
  it("opens the shared menus on hold, invokes the registered callback, and suppresses tap", () => {
    vi.useFakeTimers();
    const { canvas, action } = setup();
    canvas.focus();
    fireEvent.keyDown(document, { code: "Space", key: " " });
    act(() => vi.advanceTimersByTime(249));
    expect(screen.queryByRole("dialog", { name: "Hotbox" })).not.toBeInTheDocument();
    act(() => vi.advanceTimersByTime(1));
    const hotbox = screen.getByRole("dialog", { name: "Hotbox" });
    fireEvent.click(within(hotbox).getByRole("menuitem", { name: "File" }));
    fireEvent.click(within(hotbox).getByRole("menuitem", { name: "Save" }));
    expect(action).toHaveBeenCalledTimes(1);
    fireEvent.keyUp(document, { code: "Space", key: " " });
    expect(screen.queryByRole("dialog", { name: "Hotbox" })).not.toBeInTheDocument();
    expect(canvas).toHaveAttribute("data-maximized", "false");
    expect(canvas).toHaveFocus();
  });
  it("ignores repeat, modified Space, composition, inputs, dialogs and nonviewport context", () => {
    const { canvas, container } = setup();
    for (const options of [{ repeat: true }, { ctrlKey: true }, { isComposing: true }, { altKey: true }, { shiftKey: true }]) {
      fireEvent.keyDown(document, { code: "Space", key: " ", ...options }); fireEvent.keyUp(document, { code: "Space", key: " " });
      expect(canvas).toHaveAttribute("data-maximized", "false");
    }
    fireEvent.keyDown(screen.getByRole("textbox"), { code: "Space", key: " " }); fireEvent.keyUp(document, { code: "Space", key: " " });
    expect(canvas).toHaveAttribute("data-maximized", "false");
    fireEvent.compositionStart(document); fireEvent.keyDown(document, { code: "Space", key: " " }); fireEvent.compositionEnd(document); fireEvent.keyUp(document, { code: "Space", key: " " });
    expect(canvas).toHaveAttribute("data-maximized", "false");
    fireEvent.pointerMove(container.querySelector('[data-dock-panel="b"]')!);
    fireEvent.keyDown(document, { code: "Space", key: " " }); fireEvent.keyUp(document, { code: "Space", key: " " });
    expect(canvas).toHaveAttribute("data-maximized", "false");
  });
  it("advertises Space shortcuts only while an owned viewport panel is registered", async () => {
    let publish!: (ids: readonly string[]) => void;
    const windowHost = { ownedPanelIds: ["a", "b"], detachPanel: async () => {}, subscribeOwnedPanels: (listener: typeof publish) => { publish = listener; return () => {}; } };
    const panels = [{ id: "a", title: "Canvas", viewport: true, content: <span>a content</span> }, { id: "b", title: "Inspector", content: <span>b content</span> }];
    const view = render(<DockWorkspace panels={panels} defaultLayout={tabbedLayout} actions={[]} registration={{ appId: "hint-ownership", windowHost }} />);
    await act(async () => {});
    expect(screen.getByText("Drag tabs to dock · Space: maximize · Hold Space: menus")).toBeInTheDocument();
    act(() => publish(["b"]));
    expect(screen.getByText("Drag tabs to dock")).toBeInTheDocument();
    expect(screen.queryByText(/Space: maximize|Hold Space/)).not.toBeInTheDocument();
    view.rerender(<DockWorkspace panels={panels.filter((panel) => panel.id === "b")} defaultLayout={tabbedLayout} actions={[]} registration={{ appId: "hint-ownership", windowHost }} />);
    act(() => publish(["a", "b"]));
    expect(screen.getByText("Drag tabs to dock")).toBeInTheDocument();
    expect(screen.queryByText(/Space: maximize|Hold Space/)).not.toBeInTheDocument();
  });
  it("offers keyboard operable float/redock and keeps content identity", () => {
    const { canvas } = setup();
    const input = screen.getByRole("textbox");
    fireEvent.click(within(canvas).getByRole("button", { name: "Move Canvas" }));
    fireEvent.click(screen.getByRole("button", { name: "Float in workspace" }));
    expect(canvas).toHaveAttribute("data-floating", "true");
    expect(screen.getByRole("textbox")).toBe(input);
    fireEvent.click(within(canvas).getByRole("button", { name: "Move Canvas" }));
    fireEvent.change(screen.getByLabelText("Target panel"), { target: { value: "b" } });
    fireEvent.click(screen.getByRole("button", { name: "Dock left" }));
    expect(canvas).toHaveAttribute("data-floating", "false");
    expect(screen.getByRole("textbox")).toBe(input);
    const split = screen.getByRole("separator");
    const ratio = Number(split.getAttribute("aria-valuenow"));
    fireEvent.keyDown(split, { key: "ArrowRight" });
    expect(Number(screen.getByRole("separator").getAttribute("aria-valuenow"))).toBeGreaterThan(ratio);
  });
  it("drags a tab to another group and commits a split resize only at pointer release", () => {
    const { canvas, container, changed } = setup();
    const separator = screen.getByRole("separator");
    fireEvent(separator, new MouseEvent("pointerdown", { bubbles: true, button: 0, clientX: 600, clientY: 100 }));
    fireEvent(separator, new MouseEvent("pointermove", { bubbles: true, clientX: 650, clientY: 100 }));
    expect(changed).not.toHaveBeenCalled();
    fireEvent(separator, new MouseEvent("pointerup", { bubbles: true, clientX: 650, clientY: 100 }));
    expect(changed).toHaveBeenCalledTimes(1);
    const tab = within(canvas).getByRole("tab");
    fireEvent(tab, new MouseEvent("pointerdown", { bubbles: true, button: 0, clientX: 100, clientY: 15 }));
    fireEvent(tab, new MouseEvent("pointermove", { bubbles: true, clientX: 900, clientY: 300 }));
    expect(screen.getByText("Add as tab")).toBeInTheDocument();
    fireEvent(tab, new MouseEvent("pointerup", { bubbles: true, clientX: 900, clientY: 300 }));
    expect(within(canvas).getAllByRole("tab")).toHaveLength(2);
    expect(container.querySelector('[data-dock-panel="b"]')).toHaveAttribute("hidden");
  });
  it("saves, reloads, renames, deletes and resets named layouts through the workspace UI", async () => {
    const preferenceAdapter = createMemoryPreferenceAdapter();
    const registration = { appId: "docking-ui-test", preferenceAdapter };
    const first = setup({ registration });
    await act(async () => {});
    fireEvent.click(within(first.canvas).getByRole("button", { name: "Move Canvas" }));
    fireEvent.click(screen.getByRole("button", { name: "Float in workspace" }));
    fireEvent.click(screen.getByRole("button", { name: "Layouts" }));
    fireEvent.change(screen.getByLabelText("Layout name"), { target: { value: "Floating" } });
    fireEvent.click(screen.getByRole("button", { name: "Save layout" }));
    await act(async () => {});
    first.unmount();
    const second = setup({ registration });
    await waitFor(() => expect(second.canvas).toHaveAttribute("data-floating", "true"));
    fireEvent.click(screen.getByRole("button", { name: "Layouts · Floating" }));
    fireEvent.change(screen.getByLabelText("Layout name"), { target: { value: "Editing" } });
    fireEvent.click(screen.getByRole("button", { name: "Rename layout" }));
    expect(screen.getByRole("option", { name: "Editing" })).toBeInTheDocument();
    expect(screen.queryByRole("option", { name: "Floating" })).not.toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Reset layout" }));
    expect(second.canvas).toHaveAttribute("data-floating", "false");
    fireEvent.change(screen.getByLabelText("Saved layout"), { target: { value: "Editing" } });
    expect(second.canvas).toHaveAttribute("data-floating", "true");
    fireEvent.click(screen.getByRole("button", { name: "Delete layout" }));
    expect(screen.queryByRole("option", { name: "Editing" })).not.toBeInTheDocument();
    await act(async () => {});
  });
  it("keeps a panel visible until native window acknowledgement and restores it on return", async () => {
    let acknowledge!: () => void;
    let returned!: (ids: readonly string[]) => void;
    const windowHost = { detachPanel: () => new Promise<void>((resolve) => { acknowledge = resolve; }), subscribeReturnedPanels: (listener: typeof returned) => { returned = listener; return () => {}; } };
    const { canvas } = setup({ registration: { appId: "native", windowHost } });
    await act(async () => {});
    const input = screen.getByRole("textbox");
    fireEvent.click(within(canvas).getByRole("button", { name: "Move Canvas" }));
    fireEvent.click(screen.getByRole("button", { name: "Move to new window" }));
    expect(canvas).not.toHaveAttribute("hidden");
    await act(async () => acknowledge());
    expect(canvas).toHaveAttribute("hidden");
    act(() => returned(["a"]));
    expect(canvas).not.toHaveAttribute("hidden");
    expect(screen.getByRole("textbox")).not.toBe(input);
  });
  it("preserves a panel and displays the native host failure", async () => {
    const { canvas } = setup({ registration: { appId: "native", windowHost: { detachPanel: async () => { throw new Error("Destination unavailable"); } } } });
    await act(async () => {});
    fireEvent.click(within(canvas).getByRole("button", { name: "Move Canvas" }));
    fireEvent.click(screen.getByRole("button", { name: "Move to new window" }));
    await waitFor(() => expect(screen.getByRole("alert")).toHaveTextContent("Destination unavailable"));
    expect(canvas).not.toHaveAttribute("hidden");
  });
  it("honors a custom hold delay, ignores repeat, and Escape suppresses the pending tap", () => {
    vi.useFakeTimers();
    const { canvas } = setup({ registration: { appId: "timing", hotboxDelayMs: 500 } });
    fireEvent.keyDown(document, { key: " " });
    act(() => vi.advanceTimersByTime(300));
    fireEvent.keyDown(document, { key: " ", repeat: true });
    expect(screen.queryByRole("dialog", { name: "Hotbox" })).not.toBeInTheDocument();
    act(() => vi.advanceTimersByTime(200));
    expect(screen.getByRole("dialog", { name: "Hotbox" })).toBeInTheDocument();
    fireEvent.keyDown(document, { key: "Escape" }); fireEvent.keyUp(document, { key: " " });
    expect(canvas).toHaveAttribute("data-maximized", "false");
    expect(screen.queryByRole("dialog", { name: "Hotbox" })).not.toBeInTheDocument();
  });
  it("focuses the panel move controls and restores panel focus when cancelled", () => {
    const { canvas } = setup();
    fireEvent.click(within(canvas).getByRole("button", { name: "Move Canvas" }));
    expect(screen.getByLabelText("Target panel")).toHaveFocus();
    fireEvent.keyDown(screen.getByLabelText("Target panel"), { key: "Escape" });
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
  });
  it("excludes a dialog elsewhere in the app and editable viewport content", () => {
    const { canvas } = setup();
    const dialog = document.createElement("div"); dialog.setAttribute("role", "dialog"); document.body.append(dialog);
    fireEvent.keyDown(document, { key: " " }); fireEvent.keyUp(document, { key: " " });
    expect(canvas).toHaveAttribute("data-maximized", "false");
    dialog.remove();
    const editable = document.createElement("div"); editable.contentEditable = "true"; editable.setAttribute("contenteditable", "true"); canvas.append(editable);
    fireEvent.keyDown(editable, { key: " " }); fireEvent.keyUp(document, { key: " " });
    expect(canvas).toHaveAttribute("data-maximized", "false");
    editable.remove();
  });
  it("restores authoritative ownership on reload and never mounts a child-owned pane in main", async () => {
    let mounts = 0;
    let publish!: (ids: readonly string[]) => void;
    function Pane() { useEffect(() => { mounts++; }, []); return <p>Owned renderer</p>; }
    const windowHost = { ownedPanelIds: ["b"], persistenceScope: { workspaceId: "project", windowId: "main" }, detachPanel: async () => {}, subscribeOwnedPanels: (listener: typeof publish) => { publish = listener; return () => {}; } };
    const { canvas, container } = setup({ registration: { appId: "ownership", windowHost }, panels: [{ id: "a", title: "Canvas", viewport: true, content: <Pane /> }, { id: "b", title: "Inspector", content: <p>Properties</p> }] });
    await act(async () => {});
    expect(canvas).toHaveAttribute("hidden");
    expect(mounts).toBe(0);
    expect(container.querySelector('[data-dock-panel="b"]')).not.toHaveAttribute("hidden");
    act(() => publish(["a", "b"]));
    expect(canvas).not.toHaveAttribute("hidden");
    expect(mounts).toBe(1);
    const renderer = screen.getByText("Owned renderer");
    act(() => publish(["b"]));
    expect(canvas).toHaveAttribute("hidden");
    act(() => publish(["a", "b"]));
    expect(screen.getByText("Owned renderer")).not.toBe(renderer);
    expect(mounts).toBe(2);
  });
  it("cleans up transferred content and toolbar timers and remounts them only on return", async () => {
    vi.useFakeTimers();
    let publish!: (ids: readonly string[]) => void;
    const mounted = vi.fn(), cleaned = vi.fn(), saved = vi.fn();
    function Resource({ name }: { name: string }) {
      useEffect(() => {
        mounted(name);
        const timer = setInterval(() => saved(name), 100);
        return () => { clearInterval(timer); cleaned(name); };
      }, [name]);
      return <span>{name}</span>;
    }
    const windowHost = { ownedPanelIds: ["a", "b"], detachPanel: async () => {}, subscribeOwnedPanels: (listener: typeof publish) => { publish = listener; return () => {}; } };
    setup({ registration: { appId: "ownership-lifecycle", windowHost }, panels: [
      { id: "a", title: "Canvas", content: <Resource name="content" />, toolbar: <Resource name="toolbar" /> },
      { id: "b", title: "Inspector", content: <p>Properties</p> },
    ] });
    await act(async () => {});
    expect(mounted).toHaveBeenCalledTimes(2);
    expect(mounted).toHaveBeenCalledWith("content");
    expect(mounted).toHaveBeenCalledWith("toolbar");
    act(() => vi.advanceTimersByTime(100));
    expect(saved).toHaveBeenCalledTimes(2);
    act(() => publish(["b"]));
    expect(cleaned).toHaveBeenCalledWith("content");
    expect(cleaned).toHaveBeenCalledWith("toolbar");
    expect(screen.queryByText("content")).not.toBeInTheDocument();
    expect(screen.queryByText("toolbar")).not.toBeInTheDocument();
    act(() => vi.advanceTimersByTime(300));
    expect(saved).toHaveBeenCalledTimes(2);
    act(() => publish(["b"]));
    expect(cleaned).toHaveBeenCalledTimes(2);
    act(() => publish(["a", "b"]));
    expect(mounted).toHaveBeenCalledTimes(4);
    act(() => vi.advanceTimersByTime(100));
    expect(saved).toHaveBeenCalledTimes(4);
  });
  it("keeps inactive owned tabs mounted with their state and effects across tab switches", () => {
    const mounted = vi.fn(), cleaned = vi.fn();
    function Pane() {
      useEffect(() => { mounted(); return cleaned; }, []);
      return <input aria-label="Persistent tab state" defaultValue="initial" />;
    }
    const tabs: DockLayout = { version: 1, root: { kind: "tabs", id: "tabs", panels: ["a", "b"], active: "a" }, floating: [] };
    const { canvas, container } = setup({ defaultLayout: tabs, panels: [
      { id: "a", title: "Canvas", content: <Pane /> },
      { id: "b", title: "Inspector", content: <p>Properties</p> },
    ] });
    const input = screen.getByLabelText("Persistent tab state");
    fireEvent.change(input, { target: { value: "unsaved" } });
    fireEvent.click(within(canvas).getByRole("tab", { name: "Inspector" }));
    expect(canvas).toHaveAttribute("hidden");
    expect(input).toBeInTheDocument();
    expect(cleaned).not.toHaveBeenCalled();
    const inspector = container.querySelector('[data-dock-panel="b"]') as HTMLElement;
    fireEvent.click(within(inspector).getByRole("tab", { name: "Canvas" }));
    expect(screen.getByLabelText("Persistent tab state")).toBe(input);
    expect(input).toHaveValue("unsaved");
    expect(mounted).toHaveBeenCalledTimes(1);
    expect(cleaned).not.toHaveBeenCalled();
  });
  it("keeps a pending secondary empty, then admits only acknowledged panels and newly inherited panels", async () => {
    let publish!: (ids: readonly string[]) => void;
    const windowHost = { ownedPanelIds: [], persistenceScope: { workspaceId: "project", windowId: "child" }, detachPanel: async () => {}, subscribeOwnedPanels: (listener: typeof publish) => { publish = listener; return () => {}; } };
    const { canvas, container } = setup({ registration: { appId: "ownership", windowHost } });
    await act(async () => {});
    expect(canvas).toHaveAttribute("hidden");
    const other = container.querySelector('[data-dock-panel="b"]');
    expect(other).toHaveAttribute("hidden");
    act(() => publish(["a"]));
    expect(canvas).not.toHaveAttribute("hidden");
    expect(other).toHaveAttribute("hidden");
    fireEvent.click(screen.getByRole("button", { name: "Layouts" }));
    fireEvent.click(screen.getByRole("button", { name: "Reset layout" }));
    expect(other).toHaveAttribute("hidden");
    act(() => publish(["a", "b"]));
    expect(other).not.toHaveAttribute("hidden");
    act(() => publish([]));
    expect(canvas).toHaveAttribute("hidden");
    expect(other).toHaveAttribute("hidden");
  });
  it("publishes ownership-filtered layout snapshots on live ownership changes", async () => {
    let publish!: (ids: readonly string[]) => void;
    const windowHost = { ownedPanelIds: ["a"], detachPanel: async () => {}, subscribeOwnedPanels: (listener: typeof publish) => { publish = listener; return () => {}; } };
    const { changed } = setup({ registration: { appId: "ownership", windowHost } });
    await act(async () => {});
    expect(changed).toHaveBeenCalled();
    expect(panelIds(changed.mock.lastCall![0])).toEqual(["a"]);
    act(() => publish(["b"]));
    expect(panelIds(changed.mock.lastCall![0])).toEqual(["b"]);
  });
<<<<<<< HEAD

  it("insets the dock surface with a margin so the measured bounds exclude it", () => {
    const style = document.createElement("style");
    style.textContent = dockingCss;
    document.body.append(style);
    // jsdom does no layout, so inspect the sheet directly. The inset is a margin on the
    // scroller so the bounds DockWorkspace measures already exclude it and the canvas cannot overflow at exact fit.
    const rules = Array.from(style.sheet!.cssRules);
    const surface = rules.find((rule): rule is CSSStyleRule => rule instanceof CSSStyleRule && rule.selectorText === ".atelier-dock-surface");
    const canvas = rules.find((rule): rule is CSSStyleRule => rule instanceof CSSStyleRule && rule.selectorText === ".atelier-dock-canvas");
    expect(surface).toBeDefined();
    expect(surface!.style.margin).toBe("3px");
    expect(surface!.style.padding).toBe("");
    expect(canvas).toBeDefined();
    expect(canvas!.style.margin).toBe("");
    style.remove();
=======
  it("lays the canvas out to the measured surface and follows it when it grows or shrinks", async () => {
    vi.stubGlobal("ResizeObserver", class { constructor(callback: () => void) { callbacks.push(callback); } observe() {} disconnect() {} });
    const rect = { width: 1400, height: 900 };
    vi.spyOn(HTMLElement.prototype, "getBoundingClientRect").mockImplementation(function (this: HTMLElement) {
      const { width, height } = this.classList.contains("atelier-dock-surface") ? rect : { width: 0, height: 0 };
      return { width, height, x: 0, y: 0, top: 0, left: 0, right: width, bottom: height, toJSON() { return {}; } } as DOMRect;
    });
    const panels = [{ id: "a", title: "A", content: <span>a content</span> }, { id: "b", title: "B", content: <span>b content</span> }];
    const view = render(<DockWorkspace panels={panels} defaultLayout={layout} actions={[]} />);
    await act(async () => {});
    const canvas = () => view.container.querySelector(".atelier-dock-canvas");
    expect(canvas()).toHaveStyle({ width: "1400px", height: "900px" });
    rect.width = 1800; rect.height = 1100;
    act(() => { for (const callback of callbacks) callback(); });
    expect(canvas()).toHaveStyle({ width: "1800px", height: "1100px" });
    rect.width = 1000; rect.height = 700;
    act(() => { for (const callback of callbacks) callback(); });
    expect(canvas()).toHaveStyle({ width: "1000px", height: "700px" });
  });
  it("re-measures the surface on window resize", async () => {
    const rect = { width: 1400, height: 900 };
    vi.spyOn(HTMLElement.prototype, "getBoundingClientRect").mockImplementation(function (this: HTMLElement) {
      const { width, height } = this.classList.contains("atelier-dock-surface") ? rect : { width: 0, height: 0 };
      return { width, height, x: 0, y: 0, top: 0, left: 0, right: width, bottom: height, toJSON() { return {}; } } as DOMRect;
    });
    const panels = [{ id: "a", title: "A", content: <span>a content</span> }, { id: "b", title: "B", content: <span>b content</span> }];
    const view = render(<DockWorkspace panels={panels} defaultLayout={layout} actions={[]} />);
    await act(async () => {});
    const canvas = () => view.container.querySelector(".atelier-dock-canvas");
    expect(canvas()).toHaveStyle({ width: "1400px", height: "900px" });
    rect.width = 1800; rect.height = 1100;
    act(() => { fireEvent(window, new Event("resize")); });
    expect(canvas()).toHaveStyle({ width: "1800px", height: "1100px" });
  });
  it("keeps the dock surface's size independent of its canvas", () => {
    const css = readFileSync(join(dirname(fileURLToPath(import.meta.url)), "docking.css"), "utf8");
    const surface = css.match(/\.atelier-dock-surface \{[^}]*\}/)?.[0] ?? "";
    expect(surface).toContain("contain:size");
    expect(surface).toContain("contain-intrinsic-size:1200px 720px");
    expect(surface).toContain("margin:3px");
    const canvasRule = css.match(/\.atelier-dock-canvas \{[^}]*\}/)?.[0] ?? "";
    expect(canvasRule).toContain("position:relative");
  });
});
describe("docking hints", () => {
  const hintText = "Drag tabs to dock · Space: maximize · Hold Space: menus";
  it("shows the onboarding hint and its dismiss button by default", () => {
    setup();
    expect(screen.getByText(hintText)).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Dismiss docking hints" })).toBeInTheDocument();
  });
  it("omits the hint and the layouts copy when hints are disabled", () => {
    setup({ hints: false });
    expect(screen.queryByText(hintText)).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Dismiss docking hints" })).not.toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Layouts" }));
    expect(within(screen.getByRole("region", { name: "Saved layouts" })).queryByText(hintText)).not.toBeInTheDocument();
  });
  it("dismisses the hint for the session without an adapter and keeps it in Layouts", () => {
    setup();
    fireEvent.click(screen.getByRole("button", { name: "Dismiss docking hints" }));
    expect(screen.queryByText(hintText)).not.toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Layouts" }));
    expect(within(screen.getByRole("region", { name: "Saved layouts" })).getByText(hintText)).toBeInTheDocument();
  });
  it("persists dismissal through the preference adapter across mounts", async () => {
    const preferenceAdapter = createMemoryPreferenceAdapter();
    const registration = { appId: "hints-app", preferenceAdapter };
    const first = setup({ registration });
    await act(async () => {});
    expect(screen.getByText(hintText)).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Dismiss docking hints" }));
    await act(async () => {});
    expect((await preferenceAdapter.read(layoutPreferenceNamespace(registration), 1)).values.dockingHintsDismissed).toBe(true);
    first.unmount();
    setup({ registration });
    await act(async () => {});
    expect(screen.queryByText(hintText)).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Dismiss docking hints" })).not.toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Layouts" }));
    expect(within(screen.getByRole("region", { name: "Saved layouts" })).getByText(hintText)).toBeInTheDocument();
  });
  it("stays hidden, including on first render, when dismissal is already stored", async () => {
    const preferenceAdapter = { read: vi.fn(async () => ({ values: { dockingHintsDismissed: true } })), write: vi.fn(async () => ({ ok: true as const })) };
    setup({ registration: { appId: "hints-stored", preferenceAdapter } });
    expect(screen.queryByText(hintText)).not.toBeInTheDocument();
    await act(async () => {});
    expect(screen.queryByText(hintText)).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Dismiss docking hints" })).not.toBeInTheDocument();
  });
  it("surfaces a failed dismissal write while keeping the hint dismissed", async () => {
    const preferenceAdapter = { read: vi.fn(async () => ({ values: {} })), write: vi.fn(async () => ({ ok: false as const, error: new Error("disk full") })) };
    setup({ registration: { appId: "hints-fail", preferenceAdapter } });
    await act(async () => {});
    fireEvent.click(screen.getByRole("button", { name: "Dismiss docking hints" }));
    await act(async () => {});
    expect(screen.getByRole("alert")).toHaveTextContent("disk full");
    expect(screen.queryByText(hintText)).not.toBeInTheDocument();
>>>>>>> origin/main
  });
});
