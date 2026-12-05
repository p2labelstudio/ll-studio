// Public HTTP endpoints (http://<server>:3211/…):
//   GET /plans     what this server offers (the community edition)
//   GET /release   the newest app release published with admin:publishRelease
//   GET /health    for monitoring: {"ok":true,"edition":"community"}
import { httpRouter } from "convex/server";
import { api } from "./_generated/api";
import { httpAction } from "./_generated/server";
import { catalogue } from "./plans";

const http = httpRouter();

function json(body: unknown, status = 200, cache = "no-store") {
  return new Response(JSON.stringify(body), {
    status,
    headers: { "Content-Type": "application/json; charset=utf-8", "Cache-Control": cache, "Access-Control-Allow-Origin": "*" },
  });
}

http.route({ path: "/plans", method: "GET", handler: httpAction(async () => json(catalogue(), 200, "public, max-age=300")) });

http.route({
  path: "/release",
  method: "GET",
  handler: httpAction(async (ctx) => {
    const latest = await ctx.runQuery(api.releases.latest, {});
    return latest ? json(latest, 200, "public, max-age=300") : json({ error: "no_release" }, 404);
  }),
});

http.route({ path: "/health", method: "GET", handler: httpAction(async () => json({ ok: true, edition: "community" })) });

export default http;
