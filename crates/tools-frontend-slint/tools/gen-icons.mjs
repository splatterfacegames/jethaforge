// Regenerates ui/icons/*.svg from the lucide-react version the React UI uses, so
// both toolkits draw the same glyph outlines. Run from the repository root after
// `npm ci`:  node crates/tools-frontend-slint/tools/gen-icons.mjs
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const root = join(here, "..", "..", "..");
const lucide = join(root, "node_modules", "lucide-react");
const version = JSON.parse(readFileSync(join(lucide, "package.json"), "utf8")).version;
const out = join(here, "..", "ui", "icons");
mkdirSync(out, { recursive: true });

// Lucide stroke icons used by packages/ui, packages/viewports and the Slint design system.
const icons = [
  // Core shell & status
  "box",
  "search",
  "settings-2",
  "x",
  "loader-circle",
  "circle-check",
  "circle-alert",
  "triangle-alert",
  "info",
  // Views & domains
  "book-open",
  "book-marked",
  "file-text",
  "folder-open",
  "list",
  "layout-grid",
  "map",
  "users",
  "package",
  "rotate-ccw-clock",
  "sparkles",
  "languages",
  "shield-check",
  "message-square",
  "git-branch",
  // Controls & affordances
  "plus",
  "minus",
  "trash",
  "pencil",
  "check",
  "copy",
  "undo-2",
  "refresh-cw",
  "save",
  "download",
  "upload",
  "external-link",
  "funnel",
  "lock",
  "lock-open",
  "eye",
  "eye-off",
  "key-round",
  "bookmark",
  "tag",
  "link",
  "chevron-down",
  "chevron-right",
  "chevron-left",
  "columns-2",
];

const escape = (value) => String(value).replace(/&/g, "&amp;").replace(/"/g, "&quot;").replace(/</g, "&lt;");
for (const name of icons) {
  const { __iconNode } = await import(pathToFileURL(join(lucide, "dist", "esm", "icons", `${name}.mjs`)).href);
  const children = __iconNode.map(([tag, attributes]) => {
    const attrs = Object.entries(attributes).filter(([key]) => key !== "key").map(([key, value]) => `${key}="${escape(value)}"`).join(" ");
    return `  <${tag} ${attrs}/>`;
  });
  // Black strokes: Slint tints the image with `colorize`, the equivalent of currentColor.
  const svg = `<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="#000" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">\n<!-- lucide ${name} v${version} (ISC) -->\n${children.join("\n")}\n</svg>\n`;
  writeFileSync(join(out, `${name}.svg`), svg);
}
writeFileSync(join(out, "LICENSE"), readFileSync(join(lucide, "LICENSE"), "utf8"));
console.log(`wrote ${icons.length} lucide v${version} icons to ${out}`);
