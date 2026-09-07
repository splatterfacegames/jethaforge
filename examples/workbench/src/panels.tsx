import type { DockPanel } from "@jethac/tools-frontend-stack/ui";

/**
 * Panel IDs are stable identifiers persisted in saved layouts and carried across
 * window transfers. Every definition stays registered in every window so a panel
 * returned from a closed secondary can render. These IDs match the shared
 * named-slot default layout.
 */
export const PANEL_IDS = ["library", "view-3d", "view-2d", "objects", "inspector", "bottom"] as const;
export type PanelId = (typeof PANEL_IDS)[number];

function Placeholder({ label, hint }: { label: string; hint: string }) {
  return (
    <div style={{ padding: "12px 14px", display: "grid", gap: 6, fontSize: 13 }}>
      <strong>{label}</strong>
      <span style={{ opacity: 0.7 }}>{hint}</span>
    </div>
  );
}

export function createPanels(): DockPanel[] {
  return [
    {
      id: "library",
      title: "Library",
      content: <Placeholder label="Library" hint="Project assets and documents." />,
    },
    {
      id: "view-3d",
      title: "3D",
      viewport: true,
      content: (
        <Placeholder
          label="3D viewport"
          hint="Mount a viewport from the viewports entry here. Tap Space to maximize, hold Space for the hotbox."
        />
      ),
    },
    {
      id: "view-2d",
      title: "2D",
      viewport: true,
      content: <Placeholder label="2D viewport" hint="SVG viewport slot." />,
    },
    {
      id: "objects",
      title: "Objects",
      content: <Placeholder label="Objects" hint="Scene outline." />,
    },
    {
      id: "inspector",
      title: "Inspector",
      content: <Placeholder label="Inspector" hint="Properties for the current selection." />,
    },
    {
      id: "bottom",
      title: "Output",
      content: <Placeholder label="Output" hint="Logs and job progress." />,
    },
  ];
}
