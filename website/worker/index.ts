// p2label.com on Cloudflare: the exported site (out/) as static assets, plus /api/geo,
// the visitor's country from Cloudflare's edge (the site shows rupees in India).
interface Env {
  ASSETS: { fetch(request: Request): Promise<Response> };
}

export default {
  async fetch(request: Request, env: Env): Promise<Response> {
    const url = new URL(request.url);
    if (url.hostname === "www.p2label.com") {
      url.hostname = "p2label.com";
      return Response.redirect(url.toString(), 301);
    }
    if (url.pathname === "/api/geo") {
      const country = (request.headers.get("cf-ipcountry") ?? "").toUpperCase();
      return Response.json({ country: country === "XX" || country === "T1" ? "" : country }, { headers: { "Cache-Control": "no-store" } });
    }
    return env.ASSETS.fetch(request);
  },
};
