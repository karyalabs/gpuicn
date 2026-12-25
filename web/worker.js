// The Worker in front of the site's static files (wrangler.jsonc).
//
// The site lives at https://karyalabs.dev/gpuicn/. Its old addresses,
// ui.imajha.com and ui.jha.sh, had the same pages at the root, so a request
// there is sent to the same page under /gpuicn on the new address.

const HOME = "https://karyalabs.dev"
const BASE = "/gpuicn"

export default {
  async fetch(request, env) {
    const url = new URL(request.url)
    if (url.hostname === "karyalabs.dev") return env.ASSETS.fetch(request)

    const inBase = url.pathname === BASE || url.pathname.startsWith(`${BASE}/`)
    const path = inBase ? url.pathname : `${BASE}${url.pathname}`
    return Response.redirect(`${HOME}${path}${url.search}`, 301)
  },
}
