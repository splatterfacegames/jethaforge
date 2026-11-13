// Screenshots every React parity scenario in both themes with Chromium.
// Usage: node capture.mjs [--out renders/react] [--only id]
import { mkdirSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { createServer } from "vite";
import react from "@vitejs/plugin-react";
import { chromium } from "playwright-core";
import catalog from "./scenarios.json" with { type: "json" };

const here = dirname(fileURLToPath(import.meta.url));
const repo = resolve(here, "..", "..");
const args = process.argv.slice(2);
const option = (name, fallback) => { const i = args.indexOf(name); return i >= 0 ? args[i + 1] : fallback; };
const out = resolve(option("--out", join(here, "renders", "react")));
const only = option("--only", undefined);
mkdirSync(out, { recursive: true });

const inter = join(repo, "crates", "tools-frontend-slint", "ui", "fonts", "InterVariable.ttf").replaceAll("\\", "/");
const server = await createServer({
  root: join(here, "react"),
  configFile: false,
  logLevel: "warn",
  plugins: [react(), { name: "parity-font", transformIndexHtml: (html) => html.replace("__INTER__", inter.replace(/^\//, "")) }],
  server: { host: "127.0.0.1", port: 0, strictPort: false, fs: { allow: [repo] } },
});
await server.listen();
const base = `http://127.0.0.1:${server.httpServer.address().port}/`;
// Headless Chromium hides scrollbars by default; the desktop shell shows them.
const browser = await chromium.launch({ ignoreDefaultArgs: ["--hide-scrollbars"] });
try {
  const page = await browser.newPage({ deviceScaleFactor: 1 });
  const errors = [];
  page.on("pageerror", (error) => errors.push(error));
  for (const scenario of catalog.scenarios) {
    if (only && scenario.id !== only) continue;
    for (const theme of ["light", "dark"]) {
      await page.setViewportSize({ width: scenario.width, height: scenario.height });
      await page.goto(`${base}?scenario=${encodeURIComponent(scenario.id)}&theme=${theme}`);
      await page.waitForSelector("html[data-ready=true]", { timeout: 15000 });
      if (errors.length) throw errors[0];
      const path = join(out, `${scenario.id}-${theme}.png`);
      await page.screenshot({ path, animations: "disabled", caret: "hide" });
      console.log(path);
    }
  }
} finally {
  await browser.close();
  await server.close();
}
