import { render, screen } from "@testing-library/react";
import { createPortal } from "react-dom";
import { describe, expect, it } from "vitest";
import { ThemeProvider, WorkspaceShell, semanticTokens } from "./index";

describe("ThemeProvider", () => {
  it.each(["light", "dark"] as const)("keeps a %s shell's native controls in its own color scheme", (theme) => {
    render(<ThemeProvider theme={theme === "light" ? "dark" : "light"}><WorkspaceShell theme={theme} actions={[]} panels={[]} /></ThemeProvider>);
    expect(getComputedStyle(screen.getByRole("main")).colorScheme).toBe(theme);
  });
  it("provides nonce-bearing root tokens for setup pages and body portals and updates themes", () => {
    const content = <><p>Setup</p>{createPortal(<p>Portal</p>, document.body)}</>;
    const { container, rerender, unmount } = render(<ThemeProvider theme="dark" nonce="test-nonce">{content}</ThemeProvider>);
    const style = container.querySelector("style")!;
    expect(style.nonce).toBe("test-nonce");
    expect(style.textContent).toContain(":root");
    expect(style.textContent).toContain(`--atelier-color-canvas:${semanticTokens.dark["color-canvas"]}`);
    expect(style.textContent).toContain(`--atelier-font-sans:${semanticTokens.shared["font-sans"]}`);
    expect(getComputedStyle(document.documentElement).getPropertyValue("--atelier-color-canvas")).toBe(semanticTokens.dark["color-canvas"]);
    expect(screen.getByText("Portal").parentElement).toBe(document.body);
    expect(document.documentElement.matches(style.sheet!.cssRules[0].cssText.split(" {")[0])).toBe(true);
    rerender(<ThemeProvider theme="light" nonce="next-nonce">{content}</ThemeProvider>);
    expect(style.nonce).toBe("next-nonce");
    expect(style.textContent).toContain(`--atelier-color-canvas:${semanticTokens.light["color-canvas"]}`);
    expect(getComputedStyle(document.documentElement).getPropertyValue("--atelier-color-canvas")).toBe(semanticTokens.light["color-canvas"]);
    unmount();
    expect(style.isConnected).toBe(false);
  });

  it("leaves other providers and pre-existing root attributes intact on unmount", () => {
    document.documentElement.setAttribute("data-theme", "existing");
    const first = render(<ThemeProvider theme="light">First</ThemeProvider>);
    const second = render(<ThemeProvider theme="dark">Second</ThemeProvider>);
    first.unmount();
    expect(second.container.querySelector("style")!.textContent).toContain(semanticTokens.dark["color-canvas"]);
    second.unmount();
    expect(document.documentElement).toHaveAttribute("data-theme", "existing");
    document.documentElement.removeAttribute("data-theme");
  });
});
