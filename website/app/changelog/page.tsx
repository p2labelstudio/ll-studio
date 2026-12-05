import { readFileSync } from "node:fs";
import path from "node:path";
import type { Metadata } from "next";
import Link from "next/link";
import type { ReactNode } from "react";
import PageHead from "@/components/PageHead";
import { REPO } from "@/lib/site";

export const metadata: Metadata = {
  title: "What's new",
  description: "Every LL Studio release: what changed, when, and where to download it.",
};

type Release = { version: string; date: string; summary: string; items: string[] };

// CHANGELOG.md at the repository root, read when the site is built: the same notes the
// apps' update bar and the GitHub releases show (tools/release/notes.mjs reads it too).
function releases(): Release[] {
  const text = readFileSync(path.join(process.cwd(), "..", "CHANGELOG.md"), "utf8").replace(/\r\n/g, "\n");
  const out: Release[] = [];
  for (const section of text.split(/^## /m).slice(1)) {
    const [heading, ...lines] = section.split("\n");
    const m = /^(\d+\.\d+\.\d+) \((\d{4}-\d{2}-\d{2})\)/.exec(heading);
    if (!m) continue; // "Unreleased"
    const body = lines.join("\n").trim();
    const [summary, ...rest] = body.split(/\n\s*\n/);
    // List items, each possibly wrapped over several lines.
    const items = rest.join("\n").split(/^- /m).map((i) => i.replace(/\s*\n\s*/g, " ").trim()).filter(Boolean);
    out.push({ version: m[1], date: m[2], summary: summary.replace(/\s*\n\s*/g, " "), items });
  }
  return out;
}

/** **bold** and `code` spans; the notes use nothing else. */
function inline(text: string): ReactNode[] {
  return text.split(/(\*\*.+?\*\*|`.+?`)/g).map((part, i) => {
    if (i % 2 === 0) return part;
    return part.startsWith("`") ? <code key={i}>{part.slice(1, -1)}</code> : <b key={i}>{part.slice(2, -2)}</b>;
  });
}

const dateLabel = (iso: string) =>
  new Date(`${iso}T00:00:00Z`).toLocaleDateString("en-GB", { day: "numeric", month: "long", year: "numeric", timeZone: "UTC" });

export default function Changelog() {
  const all = releases();
  return (
    <>
      <PageHead title="What's new." lead="Every release, newest first. The apps update themselves; you can also download the latest here." color="var(--field-2)" />
      <section className="band">
        <div className="prose">
          <p>
            <Link href="/download" className="btn btn-small">
              Download the latest
            </Link>{" "}
            <a href={`${REPO}/releases`}>All releases on GitHub</a>
          </p>
          {all.map((r) => (
            <article key={r.version} aria-labelledby={`v${r.version}`}>
              <h2 id={`v${r.version}`}>
                {r.version} <small>· {dateLabel(r.date)}</small>
              </h2>
              <p>
                <b>{r.summary}</b>
              </p>
              <ul>
                {r.items.map((item, i) => (
                  <li key={i}>{inline(item)}</li>
                ))}
              </ul>
            </article>
          ))}
        </div>
      </section>
    </>
  );
}
