import { useState } from "react";
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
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
  it("tabs through ordinary links in extension-only settings", () => {
    render(<SettingsScreen registration={registration({ categories: [] })} open onOpenChange={vi.fn()} extensionSections={[
      { id: "docs", label: "Documentation", content: <a href="https://example.com">Open docs</a> },
    ]} />);
    const category = screen.getByRole("button", { name: "Documentation" });
    const docs = screen.getByRole("link", { name: "Open docs" });
    const restore = screen.getByRole("button", { name: "Restore defaults" });

    category.focus();
    fireEvent.keyDown(category, { key: "Tab" });
    expect(docs).toHaveFocus();

    restore.focus();
    fireEvent.keyDown(restore, { key: "Tab", shiftKey: true });
    expect(docs).toHaveFocus();
  });

  it("skips hidden or disabled extension controls and respects consumed Tab", () => {
    render(<SettingsScreen registration={registration({ categories: [] })} open onOpenChange={vi.fn()} extensionSections={[
      {
        id: "docs",
        label: "Documentation",
        content: <>
          <div hidden><button type="button">Hidden extension control</button></div>
          <div inert><button type="button">Inert extension control</button></div>
          <div style={{ display: "none" }}><button type="button">Display none extension control</button></div>
          <div style={{ visibility: "hidden" }}><button type="button">Visibility hidden extension control</button></div>
          <button type="button" disabled>Disabled extension control</button>
          <button type="button" tabIndex={-1}>Negative extension control</button>
          <a href="https://example.com/docs">Visible docs</a>
          <button type="button" onKeyDown={(event) => { if (event.key === "Tab") event.preventDefault(); }}>Consume Tab</button>
        </>,
      },
    ]} />);
    const category = screen.getByRole("button", { name: "Documentation" });
    const visibleLink = screen.getByRole("link", { name: "Visible docs" });
    const consumer = screen.getByRole("button", { name: "Consume Tab" });

    category.focus();
    fireEvent.keyDown(category, { key: "Tab" });
    expect(visibleLink).toHaveFocus();

    consumer.focus();
    fireEvent.keyDown(consumer, { key: "Tab" });
    expect(consumer).toHaveFocus();
  });

  it("supports extension-only settings and an empty search result", async () => {
    const user = userEvent.setup();
    render(<SettingsScreen registration={registration({ categories: [] })} open onOpenChange={vi.fn()} extensionSections={[
      { id: "backup", label: "Backup", content: <button type="button">Export backup</button> },
    ]} />);
    expect(screen.getByRole("button", { name: "Backup" })).toHaveAttribute("aria-pressed", "true");
    expect(screen.getByRole("button", { name: "Export backup" })).toBeInTheDocument();
    await user.type(screen.getByRole("searchbox"), "missing");
    expect(screen.getByText("No settings match “missing”.")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Export backup" })).not.toBeInTheDocument();
  });

  it("navigates and searches app sections by label and description without losing ordinary edits", async () => {
    const user = userEvent.setup();
    render(<SettingsScreen registration={registration()} open onOpenChange={vi.fn()} extensionSections={[
      { id: "appearance", label: "Providers", description: "Credentials and API connections", content: <label>API key<input type="password" /></label> },
    ]} />);
    await user.click(screen.getByLabelText("Dark mode"));
    await user.click(screen.getByRole("button", { name: "Providers" }));
    expect(screen.getByRole("button", { name: "Providers" })).toHaveAttribute("aria-pressed", "true");
    expect(screen.getByLabelText("API key")).toBeInTheDocument();
    const search = screen.getByRole("searchbox");
    await user.type(search, "credentials");
    expect(screen.getByRole("heading", { name: "Providers" })).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Appearance" })).not.toBeInTheDocument();
    await user.clear(search);
    await user.type(search, "providers");
    expect(screen.getByLabelText("API key")).toBeInTheDocument();
    await user.clear(search);
    await user.click(screen.getByRole("button", { name: "Appearance" }));
    expect(screen.getByLabelText("Dark mode")).toBeChecked();
  });

  it("leaves extension persistence to the app and retains focus and IME handling", async () => {
    const user = userEvent.setup();
    const adapter = createMemoryPreferenceAdapter();
    const write = vi.spyOn(adapter, "write");
    const onOpenChange = vi.fn();
    render(<SettingsScreen registration={registration({ preferenceAdapter: adapter, onSave: vi.fn() })} open onOpenChange={onOpenChange} extensionSections={[
      { id: "credentials", label: "Credentials", content: <label>API key<input type="password" /></label> },
    ]} />);
    await user.click(screen.getByLabelText("Dark mode"));
    await user.click(screen.getByRole("button", { name: "Credentials" }));
    const key = screen.getByLabelText("API key");
    await user.type(key, "app-owned-secret");
    fireEvent.keyDown(key, { key: "Escape", isComposing: true });
    expect(onOpenChange).not.toHaveBeenCalled();
    await user.tab();
    expect(screen.getByRole("button", { name: "Restore defaults" })).toHaveFocus();
    await user.click(screen.getByRole("button", { name: "Save" }));
    await waitFor(() => expect(onOpenChange).toHaveBeenCalledWith(false));
    expect(write).toHaveBeenCalledWith("sample.app", 1, { darkMode: true, zoom: 100, theme: "light" });
  });

  it("leaves an extension-consumed Escape alone", () => {
    const onOpenChange = vi.fn();
    render(<SettingsScreen registration={registration({ categories: [] })} open onOpenChange={onOpenChange} extensionSections={[
      { id: "editor", label: "Editor", content: <input aria-label="Editor" onKeyDown={event => { if (event.key === "Escape") event.preventDefault(); }} /> },
    ]} />);

    const editor = screen.getByLabelText("Editor");
    fireEvent.keyDown(editor, { key: "Escape" });

    expect(onOpenChange).not.toHaveBeenCalled();
  });

  it("leaves unconsumed modern and legacy IME Escape events alone", () => {
    const onOpenChange = vi.fn();
    render(<SettingsScreen registration={registration({ categories: [] })} open onOpenChange={onOpenChange} extensionSections={[
      { id: "editor", label: "Editor", content: <input aria-label="Editor" /> },
    ]} />);

    const editor = screen.getByLabelText("Editor");
    expect(fireEvent.keyDown(editor, { key: "Escape", isComposing: true })).toBe(true);
    expect(fireEvent.keyDown(editor, { key: "Escape", keyCode: 229 })).toBe(true);

    expect(onOpenChange).not.toHaveBeenCalled();
  });

  it("owns an ordinary Escape once without bubbling to an outer handler", () => {
    const onOpenChange = vi.fn();
    const outerKeyDown = vi.fn();
    render(<div onKeyDown={outerKeyDown}><SettingsScreen registration={registration({ categories: [] })} open onOpenChange={onOpenChange} /></div>);

    fireEvent.keyDown(screen.getByRole("dialog"), { key: "Escape" });

    expect(onOpenChange).toHaveBeenCalledTimes(1);
    expect(outerKeyDown).not.toHaveBeenCalled();
  });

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
