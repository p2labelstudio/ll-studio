import type { Metadata } from "next";
import type { ReactNode } from "react";
import Link from "next/link";
import CtaBand from "@/components/CtaBand";
import OnThisPage, { withHeadings } from "@/components/OnThisPage";
import PostCard from "@/components/PostCard";
import { post, posts } from "@/lib/posts";
import { JsonLd, SITE, crumbs } from "@/lib/seo";

const long = (iso: string) => new Date(`${iso}T00:00:00Z`).toLocaleDateString("en-GB", { day: "numeric", month: "long", year: "numeric", timeZone: "UTC" });

/** A blog post's metadata, from its entry in lib/posts.ts. */
export function articleMetadata(slug: string): Metadata {
  const p = post(slug);
  return {
    title: p.title,
    description: p.description,
    openGraph: { type: "article", publishedTime: p.date, images: ["/og.png"] },
  };
}

/** A blog post: its header, the text, links to the other posts, and the download band. */
export default function Article({ slug, children }: { slug: string; children: ReactNode }) {
  const p = post(slug);
  const others = posts.filter((x) => x.slug !== slug).slice(0, 3);
  const url = `${SITE}/blog/${slug}`;
  const { body, headings } = withHeadings(children);
  return (
    <>
      <JsonLd
        data={[
          {
            "@context": "https://schema.org",
            "@type": "BlogPosting",
            headline: p.title,
            description: p.description,
            datePublished: p.date,
            dateModified: p.date,
            mainEntityOfPage: url,
            url,
            image: `${SITE}/og.png`,
            author: { "@type": "Organization", name: "LL Studio", url: `${SITE}/` },
            publisher: { "@type": "Organization", name: "LL Studio", logo: { "@type": "ImageObject", url: `${SITE}/icon-512.png` } },
          },
          crumbs(["Blog", "/blog"], [p.title, `/blog/${slug}`]),
        ]}
      />
      <article>
        <header className="phead" style={{ background: "var(--field-2)" }}>
          <p className="post-meta" data-rv>
            <Link href="/blog">Blog</Link> · {p.topic} · <time dateTime={p.date}>{long(p.date)}</time>
          </p>
          <h1 data-rv>{p.title}</h1>
          <p className="phead-lead" data-rv style={{ ["--d" as string]: "80ms" }}>
            {p.description}
          </p>
        </header>
        <div className="band article-body">
          <div className="article-grid">
            <div className="prose">{body}</div>
            <aside className="article-rail" aria-label="More help">
              <OnThisPage headings={headings} />
              <section className="rail-card rail-try">
                <p className="rail-h">Try it with your printer</p>
                <p>Every new account gets 14 days of the Business plan. No card needed.</p>
                <Link className="btn btn-small" href="/download">
                  Download LL Studio
                </Link>
              </section>
              <section className="rail-card">
                <p className="rail-h">Stuck on something?</p>
                <p>
                  Ask us: <a href="https://app.p2label.com/support">open a ticket or chat</a>, or <Link href="/contact">write to us</Link>.
                </p>
              </section>
            </aside>
          </div>
        </div>
      </article>
      {others.length > 0 && (
        <nav className="band post-more" aria-labelledby="more-h">
          <h2 id="more-h" className="h2">
            More from the blog
          </h2>
          <ul className="post-grid">
            {others.map((o) => (
              <PostCard key={o.slug} p={o} />
            ))}
          </ul>
        </nav>
      )}
      <CtaBand />
    </>
  );
}

export { long as longDate };
