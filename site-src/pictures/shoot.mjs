// node site-src/pictures/shoot.mjs <folder> <picture of the install window> [names], then pack.py <folder>. Needs esbuild and @playwright/test, from NODE_PATH or npm install, and Chrome.
import { createRequire } from "node:module";
import { readFile } from "node:fs/promises";
import { fileURLToPath } from "node:url";
const root = fileURLToPath(new URL("../../", import.meta.url)), here = `${root}site-src/pictures/`, [out, installWindow, only] = process.argv.slice(2);
const require = createRequire(import.meta.url), { build } = require("esbuild"), { chromium } = require("@playwright/test");
const SIZES = { hero: [1200, 640], mac: [1200, 680], eyes: [1200, 640], asks: [1200, 960], looks: [1200, 960], install: [1200, 940] };
const TYPES = { html: "text/html", js: "text/javascript", webp: "image/webp", woff2: "font/woff2" };

const made = await build({ entryPoints: [`${here}pictures.js`], bundle: true, write: false, format: "esm", target: "es2022", nodePaths: (process.env.NODE_PATH ?? "").split(":").filter(Boolean) });
const find = (path) => path === "window.png" ? readFile(installWindow) : path === "index.html" ? readFile(`${here}index.html`) : path === "pictures.js" ? made.outputFiles[0].text : path.startsWith("windows/") ? readFile(here + path) : readFile(`${root}site/${path}`);
const browser = await chromium.launch({ channel: "chrome", args: ["--enable-gpu", "--use-angle=metal"] });
for (const name of only?.split(",") ?? Object.keys(SIZES)) {
  const [width, height] = SIZES[name], page = await (await browser.newContext({ viewport: { width, height }, deviceScaleFactor: 2 })).newPage();
  page.on("pageerror", (error) => console.error(name, error.message));
  page.on("console", (message) => message.type() === "error" && console.error(name, message.text()));
  await page.route("**/*", async (route) => {
    const path = new URL(route.request().url()).pathname.slice(1) || "index.html";
    try { await route.fulfill({ body: await find(path), contentType: TYPES[path.split(".").pop()] ?? "application/octet-stream" }); } catch { await route.fulfill({ status: 404, body: "" }); }
  });
  await page.goto(`https://pictures.test/?pic=${name}`);
  await page.waitForFunction(() => window.isReady, null, { timeout: 40000 });
  await page.waitForTimeout(500);
  await page.screenshot({ path: `${out}/${name}.png` });
  await page.close();
}
await browser.close();
