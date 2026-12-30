// node site-src/build.mjs [folder]. Run npm install here first, or let NODE_PATH point to folders that have three, gsap, lenis and esbuild.
import { createRequire } from "node:module";
import { cp, mkdir, readdir, rm } from "node:fs/promises";
import { fileURLToPath } from "node:url";
const here = fileURLToPath(new URL(".", import.meta.url)), out = process.argv[2] ?? `${here}../site`;
const { build } = createRequire(import.meta.url)("esbuild");
await mkdir(`${out}/art`, { recursive: true });
for (const file of await readdir(out)) if (/^app.*\.(js|txt)$/.test(file)) await rm(`${out}/${file}`);
await build({ entryPoints: [`${here}main.js`], bundle: true, minify: true, format: "esm", splitting: true, target: "es2022", outdir: out, entryNames: "app", chunkNames: "app-[hash]", legalComments: "linked", nodePaths: (process.env.NODE_PATH ?? "").split(":").filter(Boolean) });
for (const part of ["face", "laptop", "screen"]) await cp(`${here}${part}/art`, `${out}/art/${part}`, { recursive: true });
