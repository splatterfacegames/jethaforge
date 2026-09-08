import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { useState } from "react";
import { describe, expect, it, vi } from "vitest";
import { CommandPalette, type ActionPresentation } from "./CommandPalette";

function PaletteHarness({ actions }: { actions: readonly ActionPresentation[] }) {
  const [open, setOpen] = useState(false);
  return (
    <>
      <button type="button" onClick={() => setOpen(true)}>Open commands</button>
      <CommandPalette actions={actions} open={open} onOpenChange={setOpen} />
    </>
  );
}

describe("CommandPalette keyboard navigation", () => {
  it("invokes the highlighted enabled result from the search field", async () => {
    const user = userEvent.setup();
    const invoke = vi.fn();
    render(<PaletteHarness actions={[
      { id: "garment.drape", label: "Drape garment", onInvoke: invoke },
      { id: "garment.delete", label: "Delete garment", disabled: true, disabledReason: "No garment selected", onInvoke: vi.fn() },
    ]} />);

    await user.click(screen.getByRole("button", { name: "Open commands" }));
    const search = screen.getByRole("searchbox");
    await user.type(search, "drape");
    await user.keyboard("{ArrowDown}{Enter}");

    expect(invoke).toHaveBeenCalledOnce();
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
  });

  it("skips disabled results during keyboard navigation", async () => {
    const user = userEvent.setup();
    const invoke = vi.fn();
    render(<PaletteHarness actions={[
      { id: "garment.delete", label: "Delete garment", disabled: true, disabledReason: "No garment selected", onInvoke: vi.fn() },
      { id: "garment.drape", label: "Drape garment", onInvoke: invoke },
    ]} />);

    await user.click(screen.getByRole("button", { name: "Open commands" }));
    await user.keyboard("{ArrowDown}{Enter}");

    expect(invoke).toHaveBeenCalledOnce();
  });

  it("keeps the selected action through an equivalent action refresh and invokes its current callback", async () => {
    const user = userEvent.setup();
    const original = vi.fn();
    const current = vi.fn();
    const onOpenChange = vi.fn();
    const { rerender } = render(<CommandPalette open onOpenChange={onOpenChange} actions={[
      { id: "workspace.split", label: "Toggle split view", onInvoke: original },
    ]} />);

    const search = screen.getByRole("searchbox");
    await user.type(search, "toggle split view");
    await user.keyboard("{ArrowDown}");
    expect(screen.getByRole("option", { name: "Toggle split view" })).toHaveAttribute("aria-selected", "true");

    rerender(<CommandPalette open onOpenChange={onOpenChange} actions={[
      { id: "workspace.split", label: "Toggle split view", onInvoke: current },
    ]} />);

    expect(screen.getByRole("option", { name: "Toggle split view" })).toHaveAttribute("aria-selected", "true");
    await user.keyboard("{Enter}");
    expect(original).not.toHaveBeenCalled();
    expect(current).toHaveBeenCalledOnce();
    expect(onOpenChange).toHaveBeenCalledWith(false);
  });

  it.each([
    ["removed", []],
    ["disabled", [{ id: "workspace.split", label: "Toggle split view", disabled: true, onInvoke: vi.fn() }]],
  ] as const)("clears a selected action when it is %s", async (_state, replacement) => {
    const user = userEvent.setup();
    const invoke = vi.fn();
    const onOpenChange = vi.fn();
    const { rerender } = render(<CommandPalette open onOpenChange={onOpenChange} actions={[
      { id: "workspace.split", label: "Toggle split view", onInvoke: invoke },
    ]} />);

    await user.keyboard("{ArrowDown}");
    expect(screen.getByRole("option", { name: "Toggle split view" })).toHaveAttribute("aria-selected", "true");
    rerender(<CommandPalette open onOpenChange={onOpenChange} actions={replacement} />);

    expect(screen.queryByRole("option", { selected: true })).toBeNull();
    await user.keyboard("{Enter}");
    expect(invoke).not.toHaveBeenCalled();
    expect(onOpenChange).not.toHaveBeenCalled();
  });

  it("clears the selected result when the query changes", async () => {
    const user = userEvent.setup();
    render(<CommandPalette open onOpenChange={vi.fn()} actions={[
      { id: "workspace.split", label: "Toggle split view", onInvoke: vi.fn() },
    ]} />);

    const search = screen.getByRole("searchbox");
    await user.keyboard("{ArrowDown}");
    expect(screen.getByRole("option", { name: "Toggle split view" })).toHaveAttribute("aria-selected", "true");
    await user.type(search, "toggle");
    expect(screen.getByRole("option", { name: "Toggle split view" })).toHaveAttribute("aria-selected", "false");
  });

  it("restores opener focus when Escape closes from the search field", async () => {
    const user = userEvent.setup();
    render(<PaletteHarness actions={[]} />);
    const opener = screen.getByRole("button", { name: "Open commands" });

    await user.click(opener);
    expect(screen.getByRole("searchbox")).toHaveFocus();
    await user.keyboard("{Escape}");

    expect(opener).toHaveFocus();
  });

  it("keeps Tab navigation inside the open dialog", async () => {
    const user = userEvent.setup();
    render(<PaletteHarness actions={[{ id: "garment.drape", label: "Drape garment", onInvoke: vi.fn() }]} />);

    await user.click(screen.getByRole("button", { name: "Open commands" }));
    await user.keyboard("{Shift>}{Tab}{/Shift}");
    expect(screen.getByRole("option", { name: /drape garment/i })).toHaveFocus();
    await user.keyboard("{Tab}");
    expect(screen.getByRole("searchbox")).toHaveFocus();
  });

  it("lets Enter activate the focused close control after a result is selected", async () => {
    const user = userEvent.setup();
    const invoke = vi.fn();
    render(<PaletteHarness actions={[{ id: "garment.drape", label: "Drape garment", onInvoke: invoke }]} />);

    await user.click(screen.getByRole("button", { name: "Open commands" }));
    await user.keyboard("{ArrowDown}{Tab}");
    expect(screen.getByRole("button", { name: "Close command palette" })).toHaveFocus();
    await user.keyboard("{Enter}");

    expect(invoke).not.toHaveBeenCalled();
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
  });
});
