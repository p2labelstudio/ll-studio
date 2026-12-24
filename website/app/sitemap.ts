import { execFileSync } from "node:child_process";
import { readdirSync, statSync } from "node:fs";
import path from "node:path";
import type { MetadataRoute } from "next";
import { scheduled } from "@/lib/posts";

export const dynamic = "force-static";

const SITE = (process.env.NEXT_PUBLIC_SITE_URL ?? "https://p2label.com").replace(/\/$/, "");
const APP = path.join(process.cwd(), "app");

// How much each page matters to search engines, and how often it changes. Pages not listed
// get the defaults, so a new page shows up in the sitemap without touching this file.
const weight: Record<string, { priority: number; changeFrequency: MetadataRoute.Sitemap[number]["changeFrequency"] }> = {
  "/": { priority: 1, changeFrequency: "weekly" },
  "/pricing": { priority: 0.9, changeFrequency: "weekly" },
  "/download": { priority: 0.9, changeFrequency: "weekly" },
  "/features": { priority: 0.8, changeFrequency: "monthly" },
  "/changelog": { priority: 0.6, changeFrequency: "weekly" },
  "/printers": { priority: 0.8, changeFrequency: "monthly" },
  "/barcode-label-software": { priority: 0.8, changeFrequency: "monthly" },
  "/print-labels-from-excel": { priority: 0.8, changeFrequency: "monthly" },
  "/database-label-printing": { priority: 0.8, changeFrequency: "monthly" },
  "/print-anywhere": { priority: 0.7, changeFrequency: "monthly" },
  "/enterprise": { priority: 0.7, changeFrequency: "monthly" },
  "/self-host": { priority: 0.7, changeFrequency: "monthly" },
  "/docs": { priority: 0.7, changeFrequency: "monthly" },
  "/blog": { priority: 0.7, changeFrequency: "weekly" },
  "/docs/server": { priority: 0.7, changeFrequency: "monthly" },
  "/security": { priority: 0.5, changeFrequency: "monthly" },
  "/contact": { priority: 0.5, changeFrequency: "yearly" },
  "/privacy": { priority: 0.3, changeFrequency: "yearly" },
  "/terms": { priority: 0.3, changeFrequency: "yearly" },
  "/refund-policy": { priority: 0.3, changeFrequency: "yearly" },
};

// Every app/**/page.tsx that is a real public URL: no [dynamic] segments, no _private
// folders; (groups) do not appear in the URL.
function routes(dir = APP, url = ""): { route: string; file: string }[] {
  const found: { route: string; file: string }[] = [];
  for (const e of readdirSync(dir, { withFileTypes: true })) {
    if (e.isFile() && /^page\.(tsx|ts|jsx|js|mdx)$/.test(e.name)) found.push({ route: url || "/", file: path.join(dir, e.name) });
    if (!e.isDirectory() || /^[_[@]/.test(e.name) || e.name === "api") continue;
    const segment = /^\(.*\)$/.test(e.name) ? "" : `/${e.name}`;
    found.push(...routes(path.join(dir, e.name), url + segment));
  }
  return found;
}

// When the page last changed: its last commit, or the file's time where there is no git.
function changed(file: string): Date {
  try {
    const iso = execFileSync("git", ["log", "-1", "--format=%cI", "--", file], { encoding: "utf8", stdio: ["ignore", "pipe", "ignore"] }).trim();
    if (iso) return new Date(iso);
  } catch {
    // No git (for example a source download): fall back to the file's own time.
  }
  return statSync(file).mtime;
}

export default function sitemap(): MetadataRoute.Sitemap {
  return routes()
    .filter(({ route }) => !scheduled.some((p) => route === `/blog/${p.slug}`))
    .sort((a, b) => (weight[b.route]?.priority ?? 0.5) - (weight[a.route]?.priority ?? 0.5) || a.route.localeCompare(b.route))
    .map(({ route, file }) => ({
      url: route === "/" ? `${SITE}/` : `${SITE}${route}`,
      lastModified: changed(file),
      changeFrequency: weight[route]?.changeFrequency ?? "monthly",
      priority: weight[route]?.priority ?? 0.5,
    }));
}
