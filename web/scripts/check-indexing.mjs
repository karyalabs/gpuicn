// After `astro build`: what the site tells search engines (the hub's
// INDEXING.md, in karyalabs/karyalabs.dev, has the reasons). Only the 404 page
// asks to stay out, every other page names its own address as canonical, and
// the sitemap lists exactly those pages.
import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";

const NOINDEX = new Set(["404.html", "404/index.html"]);
const HOME = "https://karyalabs.dev/gpuicn/";
const dist = join(import.meta.dirname, "../dist/gpuicn");

const errors = [];
const indexable = new Set();
// `demo/` is the preview canvas, built by Trunk from site/index.html.
const pages = readdirSync(dist, { recursive: true }).filter((f) => f.endsWith(".html") && !f.startsWith("demo/"));
for (const file of pages) {
  const head = readFileSync(join(dist, file), "utf8").split("</head>")[0];
  const robots = head.match(/<meta\b[^>]*\bname="(?:robots|googlebot)"[^>]*>/i)?.[0];
  const canonical = head.match(/<link rel="canonical" href="([^"]*)"/)?.[1];
  const address = HOME + file.replace(/index\.html$/, "");
  if (NOINDEX.has(file)) {
    if (!robots?.includes("noindex")) errors.push(`${file} must be noindex`);
    if (canonical) errors.push(`${file} is noindex, so it must not name a canonical address`);
    continue;
  }
  if (robots) errors.push(`${file} has ${robots}; if that is meant, list it here and in the hub's INDEXING.md`);
  if (canonical !== address) errors.push(`${file}: canonical is ${canonical}, expected ${address}`);
  indexable.add(address);
}
const listed = new Set([...readFileSync(join(dist, "sitemap.xml"), "utf8").matchAll(/<loc>([^<]*)<\/loc>/g)].map((m) => m[1]));
for (const url of listed) if (!indexable.has(url)) errors.push(`the sitemap lists ${url}, which is not an indexable page`);
for (const url of indexable) if (!listed.has(url)) errors.push(`the sitemap leaves out ${url}`);

if (errors.length) {
  for (const e of errors) console.error(`check-indexing: ${e}`);
  process.exit(1);
}
console.log(`check-indexing: ${indexable.size} pages indexed, all in the sitemap`);
