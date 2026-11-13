// Compares renders/react/*.png with renders/slint/*.png and writes renders/diff/
// plus renders/report.{json,md,html}. Exit status is 0; the report is the result.
import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { PNG } from "pngjs";
import pixelmatch from "pixelmatch";
import catalog from "./scenarios.json" with { type: "json" };

const here = dirname(fileURLToPath(import.meta.url));
const renders = join(here, "renders");
mkdirSync(join(renders, "diff"), { recursive: true });
const rows = [];
for (const scenario of catalog.scenarios) {
  for (const theme of ["light", "dark"]) {
    const name = `${scenario.id}-${theme}.png`;
    const reactPath = join(renders, "react", name), slintPath = join(renders, "slint", name);
    if (!existsSync(reactPath) || !existsSync(slintPath)) { rows.push({ id: scenario.id, component: scenario.component, theme, status: "missing" }); continue; }
    const a = PNG.sync.read(readFileSync(reactPath)), b = PNG.sync.read(readFileSync(slintPath));
    if (a.width !== b.width || a.height !== b.height) { rows.push({ id: scenario.id, component: scenario.component, theme, status: "size-mismatch", react: [a.width, a.height], slint: [b.width, b.height] }); continue; }
    const diff = new PNG({ width: a.width, height: a.height });
    // threshold 0.1 (pixelmatch default) tolerates anti-aliasing-level differences.
    const changed = pixelmatch(a.data, b.data, diff.data, a.width, a.height, { threshold: 0.1, includeAA: false });
    writeFileSync(join(renders, "diff", name), PNG.sync.write(diff));
    // Mean absolute channel error over all pixels (0-255), a severity measure independent of the threshold.
    let error = 0;
    for (let i = 0; i < a.data.length; i += 4) error += Math.abs(a.data[i] - b.data[i]) + Math.abs(a.data[i + 1] - b.data[i + 1]) + Math.abs(a.data[i + 2] - b.data[i + 2]);
    const pixels = a.width * a.height;
    rows.push({ id: scenario.id, component: scenario.component, theme, status: "compared", width: a.width, height: a.height, changedPixels: changed, changedPercent: +(100 * changed / pixels).toFixed(3), meanChannelError: +(error / (pixels * 3)).toFixed(3) });
  }
}
writeFileSync(join(renders, "report.json"), JSON.stringify({ generated: new Date().toISOString(), rows }, null, 2));
const md = ["| Scenario | Component | Theme | Changed px | Changed % | Mean channel error |", "| --- | --- | --- | ---: | ---: | ---: |",
  ...rows.map((r) => r.status === "compared" ? `| ${r.id} | ${r.component} | ${r.theme} | ${r.changedPixels} | ${r.changedPercent} | ${r.meanChannelError} |` : `| ${r.id} | ${r.component} | ${r.theme} | ${r.status} | | |`)].join("\n");
writeFileSync(join(renders, "report.md"), md + "\n");
const html = `<!doctype html><meta charset=utf-8><title>Slint parity</title><style>body{font:13px system-ui;margin:16px;background:#888}figure{display:inline-block;margin:4px;vertical-align:top}img{display:block;image-rendering:pixelated;background:#fff}h2{margin:16px 0 4px}</style>` +
  rows.map((r) => `<h2>${r.id} · ${r.theme} · ${r.status === "compared" ? `${r.changedPercent}% changed, MAE ${r.meanChannelError}` : r.status}</h2>` + ["react", "slint", "diff"].map((kind) => `<figure><figcaption>${kind}</figcaption><img src="${kind}/${r.id}-${r.theme}.png"></figure>`).join("")).join("\n");
writeFileSync(join(renders, "report.html"), html);
console.log(md);
