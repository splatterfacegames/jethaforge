import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { MenuBar, type ActionPresentation, type MenuDefinition } from "./index";

const save = vi.fn();
const actions: ActionPresentation[] = [
  { id: "file.save", label: "Save", shortcut: "Ctrl+S", onInvoke: save },
  { id: "file.export", label: "Export", disabled: true, disabledReason: "Choose an output folder first.", onInvoke: vi.fn() },
];
const menus: MenuDefinition[] = [{
  id: "file",
  label: "File",
  items: [{ id: "save", actionId: "file.save" }, { kind: "separator", id: "divider" }, { id: "export", actionId: "file.export" }],
}];

describe("MenuBar", () => {
  it("keeps every ancestor submenu open so a deeply nested action can run", async () => {
    const user = userEvent.setup();
    const invoke = vi.fn();
    render(<MenuBar actions={[{ id: "deep.action", label: "Deep action", onInvoke: invoke }]} menus={[{
      id: "file", label: "File", items: [{ id: "level-one", kind: "submenu", label: "Level one", items: [{ id: "level-two", kind: "submenu", label: "Level two", items: [{ id: "leaf", actionId: "deep.action" }] }] }],
    }]} />);

    await user.click(screen.getByRole("menuitem", { name: "File" }));
    await user.click(screen.getByRole("menuitem", { name: "Level one" }));
    await user.click(screen.getByRole("menuitem", { name: "Level two" }));
    await user.click(screen.getByRole("menuitem", { name: "Deep action" }));

    expect(invoke).toHaveBeenCalledTimes(1);
  });

  it("dispatches the action from the same catalog used by the command palette", async () => {
    const user = userEvent.setup();
    render(<MenuBar menus={menus} actions={actions} />);

    await user.click(screen.getByRole("menuitem", { name: "File" }));
    await user.click(screen.getByRole("menuitem", { name: /save/i }));

    expect(save).toHaveBeenCalledTimes(1);
  });

  it("does not invoke a disabled action", async () => {
    const user = userEvent.setup();
    render(<MenuBar menus={menus} actions={actions} />);

    await user.click(screen.getByRole("menuitem", { name: "File" }));
    await user.click(screen.getByRole("menuitem", { name: /export/i }));

    expect(actions[1].onInvoke).not.toHaveBeenCalled();
    expect(screen.getByText("Choose an output folder first.")).toBeInTheDocument();
  });

  it("supports arrow navigation and restores menu trigger focus after Escape", async () => {
    const user = userEvent.setup();
    render(<MenuBar menus={menus} actions={actions} />);
    const trigger = screen.getByRole("menuitem", { name: "File" });

    trigger.focus();
    await user.keyboard("{ArrowDown}");
    expect(screen.getByRole("menuitem", { name: /save/i })).toHaveFocus();

    await user.keyboard("{ArrowDown}");
    expect(screen.getByRole("menuitem", { name: /export/i })).toHaveFocus();
    await user.keyboard("{Escape}");

    expect(screen.queryByRole("menu", { name: "File" })).not.toBeInTheDocument();
    expect(trigger).toHaveFocus();
  });
});
