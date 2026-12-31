import { readFileSync, readdirSync, writeFileSync } from "node:fs";

/** Resolves links against `base` and unwraps any that are not web or mail links. */
export const safeLinks = (base) => ({
  element(element) {
    const url = new URL(element.getAttribute("href"), base);
    if (["https:", "http:", "mailto:"].includes(url.protocol)) element.setAttribute("href", url.href);
    else element.removeAndKeepContent();
  },
});

// A wide table scrolls inside its own box, which the keyboard can reach,
// instead of pushing the page sideways on a phone.
const SCROLLER = '<div class="overflow-x-auto" tabindex="0" role="region" aria-label="Table">';
export const scrollTables = {
  element(element) {
    element.before(SCROLLER, { html: true });
    element.after("</div>", { html: true });
  },
};

export function renderPlatformNotes(markdown) {
  const html = Bun.markdown.html(markdown, { noHtmlBlocks: true, noHtmlSpans: true });
  return new HTMLRewriter()
    .on("h1", { element: (element) => element.remove() })
    .on("a", safeLinks("https://github.com/karyalabs/gpuicn/blob/main/docs/parity/"))
    .on("table", scrollTables)
    .transform(html);
}

if (import.meta.main) {
  const directory = new URL("../src/generated/components/", import.meta.url);
  for (const name of readdirSync(directory)) {
    const file = new URL(name, directory);
    const docs = JSON.parse(readFileSync(file, "utf8"));
    docs.parityHtml = renderPlatformNotes(docs.parity);
    writeFileSync(file, JSON.stringify(docs, null, 2) + "\n");
  }
}
