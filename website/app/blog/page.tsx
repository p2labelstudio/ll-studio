import type { Metadata } from "next";
import Link from "next/link";
import PageHead from "@/components/PageHead";
import CtaBand from "@/components/CtaBand";
import { longDate } from "@/components/Article";
import { posts } from "@/lib/posts";
import { JsonLd, crumbs } from "@/lib/seo";

export const metadata: Metadata = {
  title: "Blog: label printing guides and news",
  description:
    "Guides to printing labels from Excel and databases, barcode labels on thermal printers, switching from other label software, and what is new in LL Studio.",
  alternates: { canonical: "./", types: { "application/rss+xml": "/blog/feed.xml" } },
};

export default function Blog() {
  return (
    <>
      <JsonLd data={crumbs(["Blog", "/blog"])} />
      <PageHead
        title="Blog."
        lead="How to get labels right: printing from spreadsheets and databases, barcodes, thermal printers, and moving over from other label software."
        color="var(--field-2)"
      >
        <a href="/blog/feed.xml" className="btn btn-ghost">
          RSS feed
        </a>
      </PageHead>
      <section className="band" aria-label="Articles">
        <ul className="row-list">
          {posts.map((p) => (
            <li key={p.slug} data-rv>
              <h3>
                <Link href={`/blog/${p.slug}`}>{p.title}</Link>
              </h3>
              <div>
                <p className="post-meta">
                  {p.topic} · <time dateTime={p.date}>{longDate(p.date)}</time>
                </p>
                <p>{p.description}</p>
              </div>
            </li>
          ))}
        </ul>
      </section>
      <CtaBand />
    </>
  );
}
