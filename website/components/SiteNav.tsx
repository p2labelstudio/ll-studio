"use client";

import Link from "next/link";
import { usePathname } from "next/navigation";
import { useEffect, useRef, useState, type KeyboardEvent } from "react";
import { BrandMark } from "./LabelMark";
import { PORTAL, REPO } from "@/lib/site";

const links = [
  { href: "/features", label: "Features" },
  { href: "/print-anywhere", label: "Print anywhere" },
  { href: "/printers", label: "Printers" },
  { href: "/pricing", label: "Pricing" },
  { href: "/blog", label: "Blog" },
  { href: "/docs", label: "Docs" },
];

export default function SiteNav() {
  const [open, setOpen] = useState(false);
  const path = usePathname();
  const overlay = path === "/";
  const toggle = useRef<HTMLButtonElement>(null);
  useEffect(() => setOpen(false), [path]);
  // Esc closes the menu and goes back to its button.
  function keys(e: KeyboardEvent) {
    if (e.key !== "Escape" || !open) return;
    setOpen(false);
    toggle.current?.focus();
  }

  return (
    <header className={`nav${overlay ? " nav-overlay" : ""}${open ? " is-open" : ""}`} onKeyDown={keys}>
      <Link href="/" className="wordmark" aria-label="LL Studio home">
        <BrandMark className="wordmark-mark" />
        LL Studio
      </Link>
      <button
        className="nav-toggle"
        type="button"
        ref={toggle}
        aria-expanded={open}
        aria-controls="main-nav"
        onClick={() => setOpen((v) => !v)}
      >
        {open ? "Close" : "Menu"}
      </button>
      <nav aria-label="Main" className="nav-links" id="main-nav">
        {links.map((l) => (
          <Link
            key={l.href}
            href={l.href}
            aria-current={path === l.href ? "page" : path.startsWith(`${l.href}/`) ? "true" : undefined}
          >
            {l.label}
          </Link>
        ))}
        <a href={REPO} className="nav-gh" rel="noopener">
          <svg viewBox="0 0 16 16" width="22" height="22" aria-hidden="true" focusable="false">
            <path
              fill="currentColor"
              d="M8 0C3.58 0 0 3.58 0 8c0 3.54 2.29 6.53 5.47 7.59.4.07.55-.17.55-.38 0-.19-.01-.82-.01-1.49-2.01.37-2.53-.49-2.69-.94-.09-.23-.48-.94-.82-1.13-.28-.15-.68-.52-.01-.53.63-.01 1.08.58 1.23.82.72 1.21 1.87.87 2.33.66.07-.52.28-.87.51-1.07-1.78-.2-3.64-.89-3.64-3.95 0-.87.31-1.59.82-2.15-.08-.2-.36-1.02.08-2.12 0 0 .67-.21 2.2.82.64-.18 1.32-.27 2-.27.68 0 1.36.09 2 .27 1.53-1.04 2.2-.82 2.2-.82.44 1.1.16 1.92.08 2.12.51.56.82 1.27.82 2.15 0 3.07-1.87 3.75-3.65 3.95.29.25.54.73.54 1.48 0 1.07-.01 1.93-.01 2.2 0 .21.15.46.55.38A8.013 8.013 0 0 0 16 8c0-4.42-3.58-8-8-8Z"
            />
          </svg>
          <span className="nav-gh-text">GitHub</span>
        </a>
        <Link href={`${PORTAL}/account`}>
          Account
        </Link>
        <Link href="/download" className="btn btn-small nav-cta" data-track="cta_click" data-track-props='{"label":"download","location":"nav"}'>
          Download
        </Link>
      </nav>
    </header>
  );
}
