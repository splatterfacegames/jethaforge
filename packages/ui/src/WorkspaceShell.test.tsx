import { act, fireEvent, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { WorkspaceShell, type ActionPresentation, type MenuDefinition, type SettingsRegistration } from "./index";
import { readFileSync } from "node:fs";

const headerCss = readFileSync("packages/ui/src/styles.css", "utf8");
const dockingCss = readFileSync("packages/ui/src/docking/docking.css", "utf8");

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

type NavigatorWithUserAgentData = Navigator & {
  userAgentData?: { platform?: string };
};

function mockNavigatorPlatforms(platform: string, userAgentData?: { platform?: string }) {
  const platformGetter = vi.spyOn(navigator, "platform", "get").mockReturnValue(platform);
  const descriptor = Object.getOwnPropertyDescriptor(navigator, "userAgentData");
  Object.defineProperty(navigator, "userAgentData", { configurable: true, value: userAgentData });
  return () => {
    platformGetter.mockRestore();
    if (descriptor) Object.defineProperty(navigator, "userAgentData", descriptor);
    else delete (navigator as NavigatorWithUserAgentData).userAgentData;
  };
}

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
  it("bounds a long title without losing its full text and lets header groups reflow", () => {
    const title = "An unusually long project title ".repeat(8);
    const view = renderShell({ title, panels: [], headerTools: <button type="button">Account</button> });
    const style = document.createElement("style");
    style.textContent = headerCss + dockingCss;
    view.container.append(style);
    const label = screen.getByTitle(title.trim());
    expect(label).toHaveAttribute("title", title);
    expect(label).toHaveTextContent(title.trim());
    expect(getComputedStyle(label).textOverflow).toBe("ellipsis");
    expect(getComputedStyle(label.parentElement!).minWidth).toBe("0px");
    expect(getComputedStyle(label.parentElement!).maxWidth).not.toMatch(/^(none|)$/);
    expect(getComputedStyle(view.container.querySelector("header")!).flexWrap).toBe("wrap");
    expect(getComputedStyle(screen.getByRole("toolbar", { name: "Application tools" })).flexWrap).toBe("wrap");
    expect(getComputedStyle(view.container.querySelector("main")!).gridTemplateRows).toContain("auto");
    expect(screen.getByRole("button", { name: "Search commands" })).toBeVisible();
  });

  it("retains every menu's keyboard action and palette access in a dense header", async () => {
    const user = userEvent.setup();
    const labels = ["File", "Navigate", "Editor", "Tools", "View", "Window", "Panels", "Application", "Account", "Help"];
    const denseActions = labels.map((label, index) => ({ id: `action-${index}`, label: `${label} action`, onInvoke: vi.fn() }));
    const menus: MenuDefinition[] = labels.map((label, index) => ({ id: `menu-${index}`, label,
      items: [{ id: `item-${index}`, actionId: `action-${index}` }] }));
    const view = renderShell({ title: "A long shared workspace title", menus, actions: denseActions,
      panels: [], headerTools: <button type="button">Account preferences</button> });
    view.container.style.width = "1024px";
    const bar = screen.getByRole("menubar", { name: "Application menus" });
    expect(within(bar).getAllByRole("menuitem")).toHaveLength(10);
    within(bar).getByRole("menuitem", { name: "File" }).focus();
    await user.keyboard("{ArrowDown}");
    for (let index = 0; index < labels.length; index++) {
      expect(within(bar).getByRole("menuitem", { name: `${labels[index]} action` })).toHaveFocus();
      await user.keyboard("{Enter}");
      expect(denseActions[index].onInvoke).toHaveBeenCalledTimes(1);
      expect(within(bar).getByRole("menuitem", { name: labels[index] })).toHaveFocus();
      if (index < labels.length - 1) await user.keyboard("{ArrowRight}");
    }
    const opener = screen.getByRole("button", { name: "Search commands" });
    await user.click(opener);
    expect(screen.getByRole("searchbox")).toHaveFocus();
    expect(screen.getAllByRole("option")).toHaveLength(10);
    await user.keyboard("{Escape}");
    expect(opener).toHaveFocus();
  }, 30000);

  it("does not hide menus or settings in the narrow-header stylesheet", () => {
    const view = renderShell({ panels: [] });
    const style = document.createElement("style");
    style.textContent = headerCss;
    view.container.append(style);
    // jsdom does not lay out responsive viewports. Inspect the narrow policy
    // directly; actual fit/clipping requires the consuming app's browser probe.
    const rules = Array.from(style.sheet!.cssRules);
    const narrow = rules.find((rule): rule is CSSMediaRule =>
      rule instanceof CSSMediaRule && rule.conditionText.includes("860px"));
    expect(narrow).toBeDefined();
    for (const rule of Array.from(narrow!.cssRules)) {
      if (rule instanceof CSSStyleRule && /atelier-menu-bar|atelier-header__tools/.test(rule.selectorText)) {
        expect(rule.style.display).not.toBe("none");
      }
    }
  });

  it("shows the docking onboarding hint by default", () => {
    renderShell();
    expect(screen.getByText("Drag tabs to dock · Space: maximize · Hold Space: menus")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Dismiss docking hints" })).toBeInTheDocument();
  });

  it("omits the docking hint when dockingHints is false", () => {
    renderShell({ dockingHints: false });
    expect(screen.queryByText("Drag tabs to dock · Space: maximize · Hold Space: menus")).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Dismiss docking hints" })).not.toBeInTheDocument();
  });

  it("forwards docking commands and results to the live workspace", async () => {
    const onDockCommandResult = vi.fn();
    const view = renderShell({
      panels: [
        { id: "one", title: "One", content: <span>one content</span> },
        { id: "two", title: "Two", content: <span>two content</span> },
      ],
      dockCommand: { requestId: "shell-nav-1", kind: "activate", panelId: "two" },
      onDockCommandResult,
    });
    expect(view.container.querySelector('[data-dock-panel="two"]')).not.toHaveAttribute("hidden");
    expect(onDockCommandResult).toHaveBeenCalledWith({ requestId: "shell-nav-1", status: "applied" });
  });

  it.each([
    { platform: "Win32", userAgentData: undefined, hint: "Ctrl K", modifier: { ctrlKey: true } },
    { platform: "Linux x86_64", userAgentData: {}, hint: "Ctrl K", modifier: { ctrlKey: true } },
    { platform: "MacIntel", userAgentData: undefined, hint: "⌘K", modifier: { metaKey: true } },
  ])("falls back to the $platform command shortcut and opens the palette with it", ({ platform, userAgentData, hint, modifier }) => {
    const restorePlatforms = mockNavigatorPlatforms(platform, userAgentData);
    try {
      renderShell();
      const launcher = screen.getByRole("button", { name: "Search commands" });
      expect(launcher.querySelector("kbd")).toHaveTextContent(hint);
      fireEvent.keyDown(document, { key: "k", ...modifier });
      expect(screen.getByRole("searchbox")).toHaveFocus();
    } finally {
      restorePlatforms();
    }
  });

  it.each([
    { userAgentPlatform: "macOS", platform: "Win32", hint: "⌘K", modifier: { metaKey: true } },
    { userAgentPlatform: "MacIntel", platform: "Win32", hint: "⌘K", modifier: { metaKey: true } },
    { userAgentPlatform: "Windows", platform: "MacIntel", hint: "Ctrl K", modifier: { ctrlKey: true } },
  ])("prefers $userAgentPlatform over conflicting legacy platform data", ({ userAgentPlatform, platform, hint, modifier }) => {
    const restorePlatforms = mockNavigatorPlatforms(platform, { platform: userAgentPlatform });
    try {
      renderShell();
      const launcher = screen.getByRole("button", { name: "Search commands" });
      expect(launcher.querySelector("kbd")).toHaveTextContent(hint);
      fireEvent.keyDown(document, { key: "k", ...modifier });
      expect(screen.getByRole("searchbox")).toHaveFocus();
    } finally {
      restorePlatforms();
    }
  });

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

  it("wraps each top-level status child in its own item", () => {
    renderShell({
      status: <>
        <span>Ready</span>
        <span>Segment 1 of 3 · draft</span>
        <span>JA → EN · 1/3</span>
      </>,
    });
    const footer = screen.getByRole("contentinfo", { name: "Application status" });
    const items = Array.from(footer.children);
    expect(items).toHaveLength(3);
    expect(items.map((item) => item.textContent)).toEqual(["Ready", "Segment 1 of 3 · draft", "JA → EN · 1/3"]);
    for (const item of items) {
      expect(item).toHaveClass("atelier-status__item");
      expect(item.firstElementChild?.tagName).toBe("SPAN");
    }
  });

  it("lays status items out with a separator between them", () => {
    const view = renderShell({ status: <><span>Ready</span><span>JA → EN · 1/3</span></> });
    const style = document.createElement("style");
    style.textContent = headerCss + dockingCss;
    view.container.append(style);
    const footer = screen.getByRole("contentinfo", { name: "Application status" });
    const [first, second] = footer.querySelectorAll(".atelier-status__item");
    expect(getComputedStyle(footer).display).toBe("flex");
    expect(getComputedStyle(first).paddingLeft).toMatch(/^(0px|0|)$/);
    expect(getComputedStyle(second).paddingLeft).not.toMatch(/^(0px|0|)$/);
    // jsdom expands `border-left` only when its color is not a var(); assert the rule text directly.
    expect(headerCss).toContain(".atelier-status__item + .atelier-status__item");
    expect(headerCss).toMatch(/\.atelier-status__item \+ \.atelier-status__item \{[^}]*border-left:1px solid/);
  });

  it("renders a single string status as exactly one item", () => {
    renderShell({ status: "Ready" });
    const footer = screen.getByRole("contentinfo", { name: "Application status" });
    const items = footer.querySelectorAll(".atelier-status__item");
    expect(items).toHaveLength(1);
    expect(items[0]).toHaveTextContent("Ready");
  });

  it("renders an empty labelled status footer when status is omitted", () => {
    renderShell();
    const footer = screen.getByRole("contentinfo", { name: "Application status" });
    expect(footer.querySelectorAll(".atelier-status__item")).toHaveLength(0);
  });
});

describe("workspace shortcut integration", () => {
  it("opens only the focused shell's palette when multiple shells are mounted", () => {
    const first = renderShell({ title: "First", panels: [] });
    const second = renderShell({ title: "Second", panels: [] });
    const opener = second.container.querySelector<HTMLButtonElement>(".atelier-command-trigger")!;
    opener.focus();
    fireEvent.keyDown(opener, { key: "k", ctrlKey: true });
    expect(screen.getAllByRole("dialog", { name: "Command palette" })).toHaveLength(1);
    expect(first.container.querySelector(".atelier-palette")).toBeNull();
    expect(second.container.querySelector(".atelier-palette")).not.toBeNull();
  });

  it("opens one fallback shell when the document body has focus", () => {
    renderShell({ title: "First", panels: [] });
    renderShell({ title: "Second", panels: [] });
    fireEvent.keyDown(document.body, { key: "k", ctrlKey: true });
    expect(screen.getAllByRole("dialog", { name: "Command palette" })).toHaveLength(1);
  });

  it("passes the CSP nonce to its token stylesheet", () => {
    const { container } = renderShell({ nonce: "shell-nonce" });
    expect(container.querySelector("style")!.nonce).toBe("shell-nonce");
  });

  it.each([
    { keyCode: 229 }, { altKey: true }, { shiftKey: true }, { metaKey: true },
  ])("ignores IME and modified shortcuts: %o", (modifiers) => {
    renderShell();
    fireEvent.keyDown(document, { key: "k", ctrlKey: true, ...modifiers });
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
  });

  it("respects shortcuts already handled by an application", () => {
    renderShell();
    const event = new KeyboardEvent("keydown", { key: "k", ctrlKey: true, bubbles: true, cancelable: true });
    event.preventDefault();
    fireEvent(document, event);
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
  });

  it.each([<section role="dialog">App dialog</section>, <section role="alertdialog">App dialog</section>, <dialog open>App dialog</dialog>])("does not open over an existing dialog", (dialog) => {
    renderShell({ headerTools: dialog });
    fireEvent.keyDown(document, { key: "k", metaKey: true });
    expect(screen.queryByRole("dialog", { name: "Command palette" })).not.toBeInTheDocument();
  });

  it("allows shortcuts with a hidden dialog and preserves palette Escape handling", async () => {
    renderShell({ headerTools: <section role="dialog" hidden>Hidden dialog</section> });
    fireEvent.keyDown(document, { key: "k", metaKey: true });
    expect(screen.getByRole("dialog", { name: "Command palette" })).toBeInTheDocument();
    fireEvent.keyDown(screen.getByRole("searchbox"), { key: "Escape" });
    expect(screen.queryByRole("dialog", { name: "Command palette" })).not.toBeInTheDocument();
  });

  it.each([
    <dialog>Closed native dialog</dialog>,
    <div style={{ display: "none" }}><section role="dialog">Hidden ancestor</section></div>,
    <section role="dialog" aria-hidden="true">Hidden from accessibility</section>,
  ])("ignores inactive dialogs when opening the palette", (dialog) => {
    renderShell({ headerTools: dialog });
    fireEvent.keyDown(document, { key: "k", ctrlKey: true });
    expect(screen.getByRole("dialog", { name: "Command palette" })).toBeInTheDocument();
  });
});
