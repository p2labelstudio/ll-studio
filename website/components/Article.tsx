import type { Metadata } from "next";
import type { ReactNode } from "react";
import Link from "next/link";
import CtaBand from "@/components/CtaBand";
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
        <div className="band">
          <div className="prose">{children}</div>
        </div>
      </article>
      {others.length > 0 && (
        <nav className="band post-more" aria-labelledby="more-h">
          <h2 id="more-h" className="h2">
            More from the blog
          </h2>
          <ul className="row-list">
            {others.map((o) => (
              <li key={o.slug}>
                <h3>
                  <Link href={`/blog/${o.slug}`}>{o.title}</Link>
                </h3>
                <div>
                  <p>{o.description}</p>
                </div>
              </li>
            ))}
          </ul>
        </nav>
      )}
      <CtaBand />
    </>
  );
}

export { long as longDate };
