"use client";

import Link from "next/link";
import { usePathname } from "next/navigation";
import { allDocs } from "@/lib/docs";

/** Previous and next guide, in the order of the table of contents. */
export default function DocsPager() {
  const path = usePathname().replace(/\/$/, "") || "/";
  const i = allDocs.findIndex((p) => p.href === path);
  if (i < 0) return null;
  const prev = allDocs[i - 1];
  const next = allDocs[i + 1];
  return (
    <nav className="docs-pager" aria-label="Previous and next guide">
      {prev ? (
        <Link href={prev.href} rel="prev">
          <small>Previous</small>
          {prev.title}
        </Link>
      ) : (
        <span />
      )}
      {next && (
        <Link href={next.href} rel="next" className="docs-next">
          <small>Next</small>
          {next.title}
        </Link>
      )}
    </nav>
  );
}
