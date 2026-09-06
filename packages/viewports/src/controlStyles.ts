import type { CSSProperties } from 'react';

/** Explicit colors avoid native button backgrounds inheriting a dark host's pale text. */
export const viewportControlStyle: CSSProperties = {
  appearance: 'none',
  background: 'var(--viewport-control-background, var(--atelier-color-surface-raised, #263341))',
  color: 'var(--viewport-control-color, var(--atelier-color-text, #edf3fa))',
  border: '1px solid var(--viewport-control-border, var(--atelier-color-border, #536273))',
  borderRadius: 'var(--atelier-radius, 4px)',
  padding: '4px 8px',
  minHeight: 26,
  font: '12px/1.35 var(--atelier-font-sans, system-ui, sans-serif)',
  cursor: 'pointer',
  boxShadow: '0 1px 3px rgb(0 0 0 / 18%)',
};

export const viewportDisabledControlStyle: CSSProperties = {
  ...viewportControlStyle,
  color: 'var(--viewport-control-disabled-color, var(--atelier-color-text-muted, #a9b5c3))',
  opacity: 0.65,
  cursor: 'default',
};
