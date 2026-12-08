import Link from "next/link";
import type { Post } from "@/lib/posts";

const day = (iso: string) => new Date(`${iso}T00:00:00Z`).toLocaleDateString("en-GB", { day: "numeric", month: "long", year: "numeric", timeZone: "UTC" });
const TONE: Record<string, string> = { Guide: "var(--field-1)", Switching: "var(--field-3)", News: "var(--field-5)" };

/** A blog post as a card: topic, date, title, summary. */
export default function PostCard({ p }: { p: Post }) {
  return (
    <li>
      <Link className="post-card" href={`/blog/${p.slug}`}>
        <span className="post-card-meta">
          <span className="post-tag" style={{ background: TONE[p.topic] ?? "var(--field-2)" }}>
            {p.topic}
          </span>
          <time dateTime={p.date}>{day(p.date)}</time>
        </span>
        <span className="post-card-title">{p.title}</span>
        <span className="post-card-text">{p.description}</span>
        <span className="post-card-go">Read the guide →</span>
      </Link>
    </li>
  );
}
