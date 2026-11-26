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
    "color-surface-sunken": "#ebecf0",
    "color-border-subtle": "#ebecf0",
    "color-danger-subtle": "#ffebe6",
    "color-warning-subtle": "#fffae6",
    "color-success-subtle": "#e3fcef",
    "color-info-subtle": "#e6fcff",
    "color-purple": "#6554c0",
    "color-purple-subtle": "#eae6ff",
    "color-thread-1": "#0052cc",
    "color-thread-2": "#c9372c",
    "color-thread-3": "#a54800",
    "color-thread-4": "#1f845a",
    "color-thread-5": "#6e5dc6",
    "color-thread-6": "#ae4787",
    "color-thread-7": "#1d7f8c",
    "color-thread-8": "#b65c02",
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
    "color-surface-sunken": "#090c10",
    "color-border-subtle": "#21262d",
    "color-danger-subtle": "rgba(248, 81, 73, 0.15)",
    "color-warning-subtle": "rgba(210, 153, 34, 0.16)",
    "color-success-subtle": "rgba(63, 185, 80, 0.15)",
    "color-info-subtle": "rgba(57, 197, 207, 0.16)",
    "color-purple": "#b08cff",
    "color-purple-subtle": "rgba(176, 140, 255, 0.16)",
    "color-thread-1": "#4c9aff",
    "color-thread-2": "#ff8f73",
    "color-thread-3": "#f5cd47",
    "color-thread-4": "#57d9a3",
    "color-thread-5": "#b08cff",
    "color-thread-6": "#f797d2",
    "color-thread-7": "#39c5cf",
    "color-thread-8": "#e0823d",
  },
  shared: {
    "font-sans": "Inter, ui-sans-serif, system-ui, -apple-system, BlinkMacSystemFont, 'Segoe UI', sans-serif",
    "font-mono": "ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, monospace",
    "space-1": "4px",
    "space-2": "8px",
    "space-3": "12px",
    "space-4": "16px",
    "space-5": "20px",
    "space-6": "24px",
    "radius": "4px",
    "radius-sm": "4px",
    "radius-md": "6px",
    "radius-lg": "8px",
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
