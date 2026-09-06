import { act, fireEvent, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { useState } from "react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { ContextMenu, type ContextMenuProps } from "./ContextMenu";

afterEach(() => vi.restoreAllMocks());
const items: ContextMenuProps["items"] = [{ id: "locked", actionId: "locked" }, { id: "first", actionId: "first" }, { id: "separator", kind: "separator" }, { id: "last", actionId: "last" }];
function Harness({ invoke = vi.fn(), closed = vi.fn() }: { invoke?: () => void; closed?: () => void }) {
  const [position, setPosition] = useState<{ x: number; y: number } | null>(null);
  return <><button onClick={() => setPosition({ x: 40, y: 50 })}>Open menu</button><button>Outside</button>
    <ContextMenu position={position} onClose={() => { closed(); setPosition(null); }} label="Segment actions" items={items} actions={[
      { id: "locked", label: "Locked", disabled: true, disabledReason: "Choose a segment", onInvoke: invoke },
      { id: "first", label: "Copy", shortcut: "Ctrl C", onInvoke: invoke },
      { id: "last", label: "Delete", onInvoke: invoke },
    ]} /></>;
}

describe("ContextMenu", () => {
  it("uses menu roles, skips disabled entries, roves with arrows/Home/End and restores focus on Escape", async () => {
    const user = userEvent.setup();
    render(<Harness />);
    const opener = screen.getByRole("button", { name: "Open menu" });
    await user.click(opener);
    const first = screen.getByRole("menuitem", { name: "Copy" });
    const last = screen.getByRole("menuitem", { name: "Delete" });
    expect(screen.getByRole("menu", { name: "Segment actions" })).toBeInTheDocument();
    expect(screen.getByRole("separator")).toBeInTheDocument();
    expect(first).toHaveFocus();
    expect(first).toHaveAttribute("tabindex", "0");
    await user.keyboard("{ArrowUp}");
    expect(last).toHaveFocus();
    expect(first).toHaveAttribute("tabindex", "-1");
    await user.keyboard("{ArrowDown}{End}");
    expect(last).toHaveFocus();
    await user.keyboard("{Home}");
    expect(first).toHaveFocus();
    await user.keyboard("{Escape}");
    expect(screen.queryByRole("menu")).not.toBeInTheDocument();
    expect(opener).toHaveFocus();
  });

  it("blocks disabled activation and invokes an enabled keyboard action once", async () => {
    const user = userEvent.setup();
    const invoke = vi.fn();
    const closed = vi.fn();
    render(<Harness invoke={invoke} closed={closed} />);
    await user.click(screen.getByRole("button", { name: "Open menu" }));
    const locked = screen.getByRole("menuitem", { name: /Locked/ });
    expect(locked).toHaveAttribute("aria-disabled", "true");
    expect(locked).toHaveAccessibleDescription("Choose a segment");
    await user.click(locked);
    expect(invoke).not.toHaveBeenCalled();
    expect(closed).not.toHaveBeenCalled();
    await user.keyboard("{Home}{Enter}");
    expect(invoke).toHaveBeenCalledOnce();
    expect(closed).toHaveBeenCalledOnce();
    expect(screen.queryByRole("menu")).not.toBeInTheDocument();
  });

  it("dismisses on outside pointer interaction without stealing focus from its target", async () => {
    const user = userEvent.setup();
    render(<Harness />);
    await user.click(screen.getByRole("button", { name: "Open menu" }));
    const outside = screen.getByRole("button", { name: "Outside" });
    await user.click(outside);
    expect(screen.queryByRole("menu")).not.toBeInTheDocument();
    expect(outside).toHaveFocus();
  });

  it("ignores Escape, navigation, and activation during IME composition", async () => {
    const user = userEvent.setup();
    const invoke = vi.fn();
    render(<Harness invoke={invoke} />);
    await user.click(screen.getByRole("button", { name: "Open menu" }));
    const menu = screen.getByRole("menu");
    const first = document.activeElement;
    fireEvent.compositionStart(menu);
    for (const key of ["Escape", "ArrowDown", "Enter", " "]) fireEvent.keyDown(first!, { key });
    expect(screen.getByRole("menu")).toBeInTheDocument();
    expect(first).toHaveFocus();
    expect(invoke).not.toHaveBeenCalled();
    fireEvent.compositionEnd(menu);
    fireEvent.keyDown(first!, { key: "Escape", isComposing: true });
    fireEvent.keyDown(first!, { key: "Escape", keyCode: 229 });
    expect(screen.getByRole("menu")).toBeInTheDocument();
    await user.keyboard("{Escape}");
    expect(screen.queryByRole("menu")).not.toBeInTheDocument();
  });

  it("clamps to the viewport and repositions on resize without resetting focus on rerenders", () => {
    vi.spyOn(window, "innerWidth", "get").mockReturnValue(300);
    vi.spyOn(window, "innerHeight", "get").mockReturnValue(200);
    vi.spyOn(HTMLElement.prototype, "getBoundingClientRect").mockReturnValue({ width: 200, height: 140, x: 0, y: 0, top: 0, left: 0, right: 200, bottom: 140, toJSON() {} });
    const props = { position: { x: 290, y: 190 }, onClose: vi.fn(), items, actions: [
      { id: "first", label: "Copy", onInvoke: vi.fn() }, { id: "last", label: "Delete", onInvoke: vi.fn() },
    ] };
    const view = render(<ContextMenu {...props} />);
    const menu = screen.getByRole("menu");
    expect(menu).toHaveStyle({ left: "92px", top: "52px" });
    fireEvent.keyDown(document.activeElement!, { key: "End" });
    view.rerender(<ContextMenu {...props} onClose={vi.fn()} />);
    expect(screen.getByRole("menuitem", { name: "Delete" })).toHaveFocus();
    vi.spyOn(window, "innerWidth", "get").mockReturnValue(250);
    act(() => window.dispatchEvent(new Event("resize")));
    expect(menu).toHaveStyle({ left: "42px", top: "52px" });
  });

  it("focuses an empty menu for keyboard dismissal and closes on Tab", () => {
    const close = vi.fn();
    render(<ContextMenu position={{ x: 0, y: 0 }} items={[]} actions={[]} onClose={close} />);
    const menu = screen.getByRole("menu");
    expect(menu).toHaveFocus();
    fireEvent.keyDown(menu, { key: "Tab" });
    expect(close).toHaveBeenCalledOnce();
  });

  it("preserves focus placed outside the menu by an invoked action", async () => {
    const user = userEvent.setup();
    render(<Harness invoke={() => screen.getByRole("button", { name: "Outside" }).focus()} />);
    await user.click(screen.getByRole("button", { name: "Open menu" }));
    await user.keyboard("{Enter}");
    expect(screen.queryByRole("menu")).not.toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Outside" })).toHaveFocus();
  });
});
