import { describe, expect, expectTypeOf, it } from "vitest";
import { rootTokenCssText, semanticTokens, tokenCssText, type ThemeName } from "./index";
import { tokenCssText as sourceTokenCssText } from "./tokens";

describe("UI token exports", () => {
  it.each(["light", "dark"] as const)("exports the %s root token block", (theme) => {
    expectTypeOf(rootTokenCssText).toEqualTypeOf<(theme: ThemeName) => string>();
    const cssText = rootTokenCssText(theme);

    expect(cssText).toMatch(/^:root \{.*\}$/);
    for (const [name, value] of Object.entries({ ...semanticTokens.shared, ...semanticTokens[theme] })) {
      expect(cssText).toContain(`--atelier-${name}:${value};`);
    }
    expect(cssText).toContain(`color-scheme:${theme};`);
  });

  it("preserves the existing public token CSS export", () => {
    expect(tokenCssText).toBe(sourceTokenCssText);
  });
});
