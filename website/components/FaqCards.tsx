"use client";

import { useState, type ReactNode } from "react";

export type Faq = { tab: string; q: string; a: ReactNode };

export default function FaqCards({ items, id = "faq" }: { items: Faq[]; id?: string }) {
  const [open, setOpen] = useState(0);
  return (
    <div className="faq-stack">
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
          <div id={`${id}-p-${i}`} role="region" aria-labelledby={`${id}-b-${i}`} className="faq-a" hidden={open !== i}>
            <p>{it.a}</p>
          </div>
        </div>
      ))}
    </div>
  );
}
