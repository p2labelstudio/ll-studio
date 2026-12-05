"use client";

import Link from "next/link";
import { usePathname } from "next/navigation";
import { useEffect, useRef } from "react";
import { docs } from "@/lib/docs";

/** The developer docs' table of contents; marks the page you are on. */
export default function DocsNav() {
  const path = usePathname().replace(/\/$/, "") || "/";
  const nav = useRef<HTMLElement>(null);
  // On phones the contents are one sideways row: bring this page's link into view in it,
  // without moving the page itself.
  useEffect(() => {
    const row = nav.current;
    const here = row?.querySelector<HTMLElement>('[aria-current="page"]');
    if (!row || !here || row.scrollWidth <= row.clientWidth) return;
    row.scrollLeft = here.offsetLeft - row.offsetLeft - 16;
  }, [path]);
  return (
    <nav ref={nav} className="docs-nav" aria-label="Documentation">
      {docs.map((group) => (
        <div key={group.title} className="docs-nav-group">
          <p className="docs-nav-title">{group.title}</p>
          <ul>
            {group.pages.map((p) => (
              <li key={p.href}>
                <Link href={p.href} aria-current={path === p.href ? "page" : undefined}>
                  {p.title}
                </Link>
              </li>
            ))}
          </ul>
        </div>
      ))}
    </nav>
  );
}
