import { useState } from "react";
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import {
  createMemoryPreferenceAdapter,
  SettingsScreen,
  type SettingsRegistration,
} from "./index";

function registration(overrides: Partial<SettingsRegistration> = {}): SettingsRegistration {
  return {
    appId: "sample.app",
    version: 1,
    preferenceAdapter: createMemoryPreferenceAdapter(),
    categories: [{
      id: "appearance",
      label: "Appearance",
      fields: [
        { id: "darkMode", label: "Dark mode", type: "boolean", defaultValue: false, scope: "device" },
        { id: "zoom", label: "Zoom", type: "number", defaultValue: 100, min: 50, max: 200, scope: "device" },
        { id: "theme", label: "Theme", type: "enum", defaultValue: "light", choices: [{ value: "light", label: "Light" }, { value: "dark", label: "Dark" }], scope: "operator" },
      ],
    }, {
      id: "document",
      label: "Document",
      fields: [{ id: "title", label: "Document title", type: "text", defaultValue: "Untitled", scope: "document" }],
    }],
    ...overrides,
  };
}

function renderSettings(config = registration()) {
  return render(<SettingsScreen registration={config} open onOpenChange={vi.fn()} />);
}

describe("SettingsScreen", () => {
  it("filters fields and restores their defaults", async () => {
    const user = userEvent.setup();
    renderSettings();

    await user.type(screen.getByRole("searchbox", { name: /search settings/i }), "zoom");
    expect(screen.getByLabelText("Zoom")).toBeInTheDocument();
    expect(screen.queryByLabelText("Dark mode")).not.toBeInTheDocument();

    await user.clear(screen.getByRole("searchbox", { name: /search settings/i }));
    await user.click(screen.getByLabelText("Dark mode"));
    await user.click(screen.getByRole("button", { name: /restore defaults/i }));
    expect(screen.getByLabelText("Dark mode")).not.toBeChecked();
  });

  it("cancels unsaved changes", async () => {
    const user = userEvent.setup();
    const onOpenChange = vi.fn();
    render(<SettingsScreen registration={registration()} open onOpenChange={onOpenChange} />);

    await user.click(screen.getByLabelText("Dark mode"));
    await user.click(screen.getByRole("button", { name: "Cancel" }));

    expect(onOpenChange).toHaveBeenCalledWith(false);
  });

  it("does not discard an edited draft when its parent rerenders", async () => {
    const user = userEvent.setup();
    const config = registration();
    const view = render(<SettingsScreen registration={config} open onOpenChange={vi.fn()} />);

    await user.click(screen.getByLabelText("Dark mode"));
    view.rerender(<SettingsScreen registration={{ ...config }} open onOpenChange={vi.fn()} />);

    expect(screen.getByLabelText("Dark mode")).toBeChecked();
  });

  it("moves focus into the dialog, contains Tab, and restores the opener on Cancel", async () => {
    const user = userEvent.setup();
    function Harness() {
      const [open, setOpen] = useState(false);
      return <><button type="button" onClick={() => setOpen(true)}>Background action</button><SettingsScreen registration={registration()} open={open} onOpenChange={setOpen} /></>;
    }
    render(<Harness />);
    const background = screen.getByRole("button", { name: "Background action" });
    await user.click(background);

    expect(screen.getByRole("searchbox", { name: /search settings/i })).toHaveFocus();
    await user.keyboard("{Shift>}{Tab}{/Shift}");
    expect(screen.getByRole("button", { name: "Save" })).toHaveFocus();
    await user.keyboard("{Escape}");

    expect(background).toHaveFocus();
  });

  it("restores an appearance preview when Cancel discards it", async () => {
    const user = userEvent.setup();
    const onValueChange = vi.fn();
    renderSettings(registration({ appearance: { fieldId: "theme", onValueChange } }));

    await user.selectOptions(screen.getByLabelText("Theme"), "dark");
    await user.click(screen.getByRole("button", { name: "Cancel" }));

    expect(onValueChange).toHaveBeenNthCalledWith(1, "dark");
    expect(onValueChange).toHaveBeenNthCalledWith(2, "light");
  });

  it("blocks save for an invalid bounded number", async () => {
    const user = userEvent.setup();
    const save = vi.fn();
    renderSettings(registration({ onSave: save }));

    await user.clear(screen.getByLabelText("Zoom"));
    await user.type(screen.getByLabelText("Zoom"), "300");
    await user.click(screen.getByRole("button", { name: "Save" }));

    expect(screen.getByText("Must be at most 200.")).toBeInTheDocument();
    expect(save).not.toHaveBeenCalled();
  });

  it("keeps draft values after an asynchronous save failure so they can be retried", async () => {
    const user = userEvent.setup();
    const save = vi.fn().mockRejectedValueOnce(new Error("Network unavailable"));
    renderSettings(registration({ onSave: save }));

    await user.click(screen.getByRole("button", { name: "Document" }));
    await user.clear(screen.getByLabelText("Document title"));
    await user.type(screen.getByLabelText("Document title"), "Proposal");
    await user.click(screen.getByRole("button", { name: "Save" }));

    expect(await screen.findByText("Network unavailable")).toBeInTheDocument();
    expect(screen.getByLabelText("Document title")).toHaveValue("Proposal");
  });
});
