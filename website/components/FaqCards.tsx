"use client";

import { useEffect, useRef, useState, type ReactNode } from "react";

export type Faq = { tab: string; q: string; a: ReactNode };

export default function FaqCards({ items, id = "faq" }: { items: Faq[]; id?: string }) {
  const [open, setOpen] = useState(0);
  const stack = useRef<HTMLDivElement>(null);

  // Closed answers stay findable: hidden="until-found" lets the browser's find-in-page (and
  // text-fragment links from search results) open the card that holds the match. React only
  // writes hidden as a plain boolean, so the value is set here after each render.
  useEffect(() => {
    stack.current?.querySelectorAll<HTMLElement>(".faq-a[hidden]").forEach((el) => el.setAttribute("hidden", "until-found"));
  }, [open]);

  useEffect(() => {
    const el = stack.current;
    if (!el) return;
    const onMatch = (e: Event) => {
      const i = Number((e.target as HTMLElement).dataset.i);
      if (Number.isInteger(i)) setOpen(i);
    };
    el.addEventListener("beforematch", onMatch);
    return () => el.removeEventListener("beforematch", onMatch);
  }, []);

  return (
    <div className="faq-stack" ref={stack}>
      {items.map((it, i) => (
        <div
          key={it.tab}
          className={`faq-card c${i % 3}${open === i ? " open" : ""}`}
          style={{ ["--i" as string]: i }}
        >
          <button
            id={`${id}-b-${i}`}
            aria-expanded={open === i}
            aria-controls={`${id}-p-${i}`}
            onClick={() => setOpen(open === i ? -1 : i)}
          >
            <span className="faq-tab">{it.tab}</span>
            <span className="faq-q">{it.q}</span>
          </button>
          <div
            id={`${id}-p-${i}`}
            role="region"
            aria-labelledby={`${id}-b-${i}`}
            className="faq-a"
            data-i={i}
            hidden={open !== i}
          >
            <p>{it.a}</p>
          </div>
        </div>
      ))}
    </div>
  );
}
