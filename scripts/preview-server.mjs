// What screenshots.mjs and thumbnails.mjs share: the `--name value` arguments,
// a local server for the built previews, and Chromium drawing without a GPU
// (set CHROMIUM_PATH to use another binary than Playwright's).

import { createServer } from "node:http";
import { readFileSync, existsSync, statSync } from "node:fs";
import { extname, join, resolve } from "node:path";
import { chromium } from "playwright";

export const args = Object.fromEntries(
  process.argv.slice(2).map((arg, i, all) =>
    arg.startsWith("--") ? [arg.slice(2), all[i + 1]?.startsWith("--") || all[i + 1] === undefined ? "true" : all[i + 1]] : [],
  ).filter((pair) => pair.length),
);
export const dist = resolve(args.dist ?? "web/public/demo");
if (!existsSync(join(dist, "index.html"))) {
  console.error(`No built previews at ${dist}; run trunk build first.`);
  process.exit(2);
}

const types = { ".html": "text/html", ".js": "text/javascript", ".wasm": "application/wasm", ".css": "text/css", ".ttf": "font/ttf", ".svg": "image/svg+xml", ".png": "image/png", ".json": "application/json" };
export const server = createServer((request, response) => {
  const url = new URL(request.url, "http://localhost");
  let path = join(dist, url.pathname.replace(/^\/gpuicn\/demo\//, "/"));
  if (!existsSync(path) || statSync(path).isDirectory()) path = join(dist, "index.html");
  response.writeHead(200, {
    "Content-Type": types[extname(path)] ?? "application/octet-stream",
    "Cross-Origin-Embedder-Policy": "require-corp",
    "Cross-Origin-Opener-Policy": "same-origin",
  });
  response.end(readFileSync(path));
});
await new Promise((ready) => server.listen(0, "127.0.0.1", ready));
export const origin = `http://127.0.0.1:${server.address().port}`;

export const browser = await chromium.launch({
  executablePath: process.env.CHROMIUM_PATH || undefined,
  args: ["--use-angle=swiftshader", "--enable-unsafe-swiftshader", "--no-sandbox", "--disable-gpu-sandbox"],
});
