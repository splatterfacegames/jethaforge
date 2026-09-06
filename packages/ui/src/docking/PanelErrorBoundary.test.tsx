import { act, fireEvent, render, screen, within } from "@testing-library/react";
import { useEffect } from "react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { DockWorkspace } from "./DockWorkspace";
import type { DockLayout } from "./model";

const layout: DockLayout = {
  version: 1,
  root: { kind: "split", id: "split", axis: "horizontal", ratio: .4,
    first: { kind: "tabs", id: "editor-tabs", panels: ["editor"], active: "editor" },
    second: { kind: "tabs", id: "qa-tabs", panels: ["qa"], active: "qa" } },
  floating: [],
};
afterEach(() => vi.restoreAllMocks());

describe("panel error isolation", () => {
  it("keeps the healthy editor and layout intact, logs diagnostics, and retries only on request", () => {
    const diagnostics = vi.spyOn(console, "error").mockImplementation(() => {});
    const fault = new Error("QA result was malformed");
    let fail = false;
    let editorMounts = 0;
    let qaMounts = 0;
    let qaRenders = 0;
    const changed = vi.fn();
    function Editor() {
      useEffect(() => { editorMounts++; }, []);
      return <input aria-label="Draft" defaultValue="" />;
    }
    function QA() {
      qaRenders++;
      useEffect(() => { qaMounts++; }, []);
      if (fail) throw fault;
      return <p>QA ready</p>;
    }
    const workspace = () => <DockWorkspace panels={[
      { id: "editor", title: "Editor", content: <Editor /> },
      { id: "qa", title: "QA", content: <QA /> },
    ]} defaultLayout={layout} actions={[]} onLayoutChange={changed} />;
    const view = render(workspace());
    const draft = screen.getByLabelText("Draft");
    fireEvent.change(draft, { target: { value: "Unsaved translation" } });
    fail = true;
    view.rerender(workspace());
    expect(screen.getByRole("alert")).toHaveTextContent("Panel unavailable");
    expect(screen.getByLabelText("Draft")).toBe(draft);
    expect(draft).toHaveValue("Unsaved translation");
    expect(screen.getByRole("article", { name: "QA" })).toBeVisible();
    expect(diagnostics).toHaveBeenCalledWith("Panel qa failed to render", fault, expect.objectContaining({ componentStack: expect.any(String) }));
    const attempts = qaRenders;
    fail = false;
    view.rerender(workspace());
    expect(qaRenders).toBe(attempts);
    expect(screen.queryByText("QA ready")).not.toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Retry panel" }));
    expect(screen.getByText("QA ready")).toBeVisible();
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
    expect(screen.getByLabelText("Draft")).toBe(draft);
    expect(draft).toHaveValue("Unsaved translation");
    expect(editorMounts).toBe(1);
    expect(qaMounts).toBe(2);
    expect(changed).not.toHaveBeenCalled();
  });

  it("keeps a repeatedly failing panel isolated when retry fails", () => {
    vi.spyOn(console, "error").mockImplementation(() => {});
    function Broken(): never { throw new Error("Still unavailable"); }
    render(<DockWorkspace panels={[
      { id: "editor", title: "Editor", content: <input aria-label="Draft" /> },
      { id: "qa", title: "QA", content: <Broken /> },
    ]} defaultLayout={layout} actions={[]} />);
    const editor = screen.getByLabelText("Draft");
    fireEvent.click(screen.getByRole("button", { name: "Retry panel" }));
    expect(screen.getByRole("alert")).toHaveTextContent("Panel unavailable");
    expect(screen.getByLabelText("Draft")).toBe(editor);
  });

  it("does not render unowned content, and isolates it only after ownership is granted", () => {
    vi.spyOn(console, "error").mockImplementation(() => {});
    const attempt = vi.fn();
    let publish!: (ids: readonly string[]) => void;
    const windowHost = { ownedPanelIds: ["editor"], detachPanel: vi.fn(async () => {}), subscribeOwnedPanels: (listener: typeof publish) => { publish = listener; return () => {}; } };
    function Broken(): never { attempt(); throw new Error("Failed after ownership"); }
    render(<DockWorkspace panels={[
      { id: "editor", title: "Editor", content: <input aria-label="Draft" /> },
      { id: "qa", title: "QA", content: <Broken /> },
    ]} defaultLayout={layout} actions={[]} registration={{ appId: "boundary", windowHost }} />);
    expect(attempt).not.toHaveBeenCalled();
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
    act(() => publish(["editor", "qa"]));
    expect(attempt).toHaveBeenCalled();
    expect(within(screen.getByRole("article", { name: "QA" })).getByRole("alert")).toHaveTextContent("Panel unavailable");
    expect(screen.getByLabelText("Draft")).toBeVisible();
  });
});
