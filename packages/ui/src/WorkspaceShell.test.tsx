import { act, fireEvent, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { WorkspaceShell, type ActionPresentation, type MenuDefinition, type SettingsRegistration } from "./index";

const actions: ActionPresentation[] = [
  { id: "file.save", label: "Save garment", aliases: ["write"], onInvoke: vi.fn() },
  {
    id: "simulation.drape",
    label: "Drape garment",
    disabled: true,
    disabledReason: "Choose a fabric before draping.",
    onInvoke: vi.fn(),
  },
];

function renderShell(overrides: Partial<React.ComponentProps<typeof WorkspaceShell>> = {}) {
  return render(
    <WorkspaceShell
      title="Atelier"
      library={<p>Library content</p>}
      view3d={<p>3D editor</p>}
      view2d={<p>2D editor</p>}
      objects={<p>Objects</p>}
      inspector={<p>Properties</p>}
      bottom={<p>Timeline</p>}
      actions={actions}
      {...overrides}
    />,
  );
}

describe("WorkspaceShell", () => {
  it("uses registered menus and opens the shared settings screen from the palette action", async () => {
    const user = userEvent.setup();
    const menus: MenuDefinition[] = [{ id: "file", label: "File", items: [{ id: "save", actionId: "file.save" }] }];
    const settings: SettingsRegistration = {
      appId: "shell.test",
      version: 1,
      categories: [{ id: "general", label: "General", fields: [{ id: "compact", label: "Compact mode", type: "boolean", defaultValue: false, scope: "device" }] }],
    };
    renderShell({ menus, settings });

    await user.click(screen.getByRole("menuitem", { name: "File" }));
    await user.click(screen.getByRole("menuitem", { name: /save garment/i }));
    expect(actions[0].onInvoke).toHaveBeenCalledTimes(1);

    await user.click(screen.getByRole("button", { name: /search commands/i }));
    await user.click(screen.getByRole("option", { name: /save garment/i }));
    expect(actions[0].onInvoke).toHaveBeenCalledTimes(2);

    await user.click(screen.getByRole("button", { name: /search commands/i }));
    await user.click(screen.getByRole("option", { name: /settings/i }));
    expect(screen.getByRole("dialog", { name: "Settings" })).toBeInTheDocument();
  });

  it("does not render an enabled settings button without a settings registration", () => {
    renderShell();
    expect(screen.queryByRole("button", { name: /workspace settings/i })).not.toBeInTheDocument();
  });

  it("filters palette actions and explains unavailable actions without invoking them", async () => {
    const user = userEvent.setup();
    renderShell();

    await user.keyboard("{Control>}k{/Control}");
    await user.type(screen.getByRole("searchbox"), "drape");

    expect(screen.getByText("Drape garment")).toBeInTheDocument();
    expect(screen.getByText("Choose a fabric before draping.")).toBeInTheDocument();
    await user.click(screen.getByRole("option", { name: /drape garment/i }));
    expect(actions[1].onInvoke).not.toHaveBeenCalled();
  });

  it("returns focus to the opener when Escape closes the palette", async () => {
    const user = userEvent.setup();
    renderShell();
    const opener = screen.getByRole("button", { name: /search commands/i });

    await user.click(opener);
    expect(screen.getByRole("searchbox")).toHaveFocus();
    await user.keyboard("{Escape}");

    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    expect(opener).toHaveFocus();
  });

  it("does not open the palette while an IME composition is active", () => {
    renderShell();
    act(() => {
      fireEvent.compositionStart(document.body);
      fireEvent.keyDown(document, { key: "k", ctrlKey: true, isComposing: true });
    });

    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
  });

  it("resizes the library dock with keyboard arrow keys", async () => {
    const user = userEvent.setup();
    renderShell();
    const separator = screen.getByRole("separator", { name: /resize library/i });
    const initialWidth = Number(separator.getAttribute("aria-valuenow"));

    separator.focus();
    await user.keyboard("{ArrowRight}");

    expect(Number(separator.getAttribute("aria-valuenow"))).toBeGreaterThan(initialWidth);
  });

  it("clamps restored dock widths to their supported range", () => {
    renderShell({ initialLayout: { libraryWidth: 20, rightDockWidth: 900 } });

    expect(screen.getByRole("separator", { name: /resize library/i })).toHaveAttribute("aria-valuenow", "176");
    expect(screen.getByRole("separator", { name: /resize properties/i })).toHaveAttribute("aria-valuenow", "440");
  });

  it("grows the right dock when its keyboard handle moves toward the editor", async () => {
    const user = userEvent.setup();
    renderShell();
    const separator = screen.getByRole("separator", { name: /resize properties/i });
    const initialWidth = Number(separator.getAttribute("aria-valuenow"));

    separator.focus();
    await user.keyboard("{ArrowLeft}");

    expect(Number(separator.getAttribute("aria-valuenow"))).toBeGreaterThan(initialWidth);
  });
});
