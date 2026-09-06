import type { ReactNode } from "react";
import { rootTokenCssText, tokenCssText, type ThemeName } from "./tokens";

export interface ThemeProviderProps {
  children?: ReactNode;
  theme?: ThemeName;
  /** CSP nonce supplied by the host for the generated token stylesheet. */
  nonce?: string;
}

/**
 * Install once at the application root for auth/setup pages and body portals.
 * Styles follow normal CSS cascade order when multiple providers are mounted;
 * unmounting removes only this provider's stylesheet, without changing root attributes.
 */
export function ThemeProvider({ children, theme = "light", nonce }: ThemeProviderProps) {
  return <><style nonce={nonce}>{rootTokenCssText(theme)}{tokenCssText}</style>{children}</>;
}
