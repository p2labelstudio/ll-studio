// Runs after `next build`: takes the pages of posts that are not out yet (lib/posts.ts) out of
// the exported site, so their addresses answer 404 until a build on or after their day.
// `--due` instead prints the posts dated today, for the Website workflow's morning check.
import { readdirSync, rmSync } from "node:fs";
import path from "node:path";
import { dueToday, scheduled } from "../lib/posts.ts";

if (process.argv.includes("--due")) {
  console.log(dueToday.map((p) => p.slug).join(" "));
} else {
  const blog = path.join(import.meta.dirname, "..", "out", "blog");
  for (const p of scheduled) {
    // <slug>.html, <slug>.txt and the <slug>/ folder.
    const files = readdirSync(blog).filter((f) => f === p.slug || f.startsWith(`${p.slug}.`));
    if (!files.length) throw new Error(`No exported page for the scheduled post "${p.slug}"`);
    for (const f of files) rmSync(path.join(blog, f), { recursive: true });
    console.log(`Held back until ${p.date}: /blog/${p.slug}`);
  }
}
