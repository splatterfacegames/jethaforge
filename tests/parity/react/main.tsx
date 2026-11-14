import { createRoot } from "react-dom/client";
import { ThemeProvider } from "../../../packages/ui/src/index";
import type { ThemeName } from "../../../packages/ui/src/tokens";
import catalog from "../scenarios.json";
import { scenarios } from "./scenarios";

const params = new URLSearchParams(location.search);
const id = params.get("scenario") ?? "";
const theme = (params.get("theme") === "dark" ? "dark" : "light") satisfies ThemeName;
const entry = catalog.scenarios.find((scenario) => scenario.id === id);
const Scenario = scenarios[id];
if (!entry || !Scenario) throw new Error(`unknown parity scenario ${id}`);

// `.atelier-shell` scopes the tokens and base font; `display: block` replaces the
// shell's grid so each scenario lays out on its own.
createRoot(document.getElementById("root")!).render(
  <ThemeProvider theme={theme}>
    <main className="atelier-shell" data-theme={theme} style={{ display: "block", width: entry.width, height: entry.height, position: "relative" }}>
      <Scenario />
    </main>
  </ThemeProvider>,
);
document.documentElement.dataset.ready = "pending";
// Effects (toasts, an opened menu, loaded settings) settle within a few frames.
void document.fonts.ready.then(() => setTimeout(() => requestAnimationFrame(() => { document.documentElement.dataset.ready = "true"; }), 150));
