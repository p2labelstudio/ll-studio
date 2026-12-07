import { posts } from "@/lib/posts";
import { SITE } from "@/lib/seo";

export const dynamic = "force-static";

const esc = (s: string) => s.replace(/[&<>"']/g, (c) => `&#${c.charCodeAt(0)};`);

/** The blog as an RSS 2.0 feed, for feed readers and for search engines to find new posts. */
export function GET() {
  const items = posts
    .map((p) => {
      const url = `${SITE}/blog/${p.slug}`;
      return `<item><title>${esc(p.title)}</title><link>${url}</link><guid>${url}</guid><pubDate>${new Date(`${p.date}T00:00:00Z`).toUTCString()}</pubDate><description>${esc(p.description)}</description></item>`;
    })
    .join("");
  const xml = `<?xml version="1.0" encoding="UTF-8"?><rss version="2.0"><channel><title>LL Studio blog</title><link>${SITE}/blog</link><description>Label printing guides and news from LL Studio.</description><language>en</language>${items}</channel></rss>`;
  return new Response(xml, { headers: { "Content-Type": "application/rss+xml; charset=utf-8" } });
}
