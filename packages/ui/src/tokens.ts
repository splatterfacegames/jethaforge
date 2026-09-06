export type ThemeName = "light" | "dark";

/** The sole semantic color/space source for the shared UI. */
export const semanticTokens = {
  light: {
    "color-canvas": "#f4f5f7",
    "color-surface": "#ffffff",
    "color-surface-raised": "#fafbfc",
    "color-surface-hover": "#ebecf0",
    "color-text": "#172b4d",
    "color-text-muted": "#6b778c",
    "color-border": "#dfe1e6",
    "color-border-strong": "#a5adba",
    "color-accent": "#0052cc",
    "color-on-accent": "#ffffff",
    "color-accent-subtle": "#deebff",
    "color-danger": "#bf2600",
    "color-success": "#006644",
    "color-warning": "#974f0c",
    "color-shadow": "rgba(9, 30, 66, 0.16)",
  },
  dark: {
    "color-canvas": "#0d1117",
    "color-surface": "#161b22",
    "color-surface-raised": "#1f2937",
    "color-surface-hover": "#30363d",
    "color-text": "#e6edf3",
    "color-text-muted": "#8b949e",
    "color-border": "#30363d",
    "color-border-strong": "#6e7681",
    "color-accent": "#58a6ff",
    "color-on-accent": "#0d1117",
    "color-accent-subtle": "rgba(56, 139, 253, 0.18)",
    "color-danger": "#f85149",
    "color-success": "#3fb950",
    "color-warning": "#d29922",
    "color-shadow": "rgba(0, 0, 0, 0.34)",
  },
  shared: {
    "font-sans": "Inter, ui-sans-serif, system-ui, -apple-system, BlinkMacSystemFont, 'Segoe UI', sans-serif",
    "font-mono": "ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, monospace",
    "space-1": "4px",
    "space-2": "8px",
    "space-3": "12px",
    "space-4": "16px",
    "radius": "4px",
    "header-height": "38px",
  },
} as const;

function declarationBlock(tokens: Record<string, string>) {
  return Object.entries(tokens)
    .map(([name, value]) => `--atelier-${name}:${value};`)
    .join("");
}

/** Root-scoped tokens also reach portals mounted directly under document.body. */
export function rootTokenCssText(theme: ThemeName) {
  return `:root {${declarationBlock({ ...semanticTokens.shared, ...semanticTokens[theme] })}color-scheme:${theme};}`;
}

/** CSS variables are generated from semanticTokens so there is no parallel token table. */
export const tokenCssText = `
.atelier-shell {${declarationBlock({ ...semanticTokens.shared, ...semanticTokens.light })}color-scheme:light;}
.atelier-shell[data-theme="dark"] {${declarationBlock(semanticTokens.dark)}color-scheme:dark;}
`;
