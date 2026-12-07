"use client";

import { useEffect, useRef, useState, type ReactNode } from "react";
import Shot from "./Shot";

const items: { name: string; fact: string; color: string; node: ReactNode }[] = [
  {
    name: "Design",
    fact: "Text, barcodes, QR codes, images, shapes, tables and arc text, with layers, guides and undo.",
    color: "var(--field-1)",
    node: <Shot name="pc-designer" alt="The LL Studio designer on Windows, with a jam label open and its barcode selected" />,
  },
  {
    name: "Data",
    fact: "Import CSV, Excel, ODS or TXT, or connect a database. One label per record, with serials and dates.",
    color: "var(--field-3)",
    node: <Shot name="pc-data" alt="The Data tab with a products spreadsheet loaded and three records ticked" />,
  },
  {
    name: "Print",
    fact: "Print this record, all, a range or the ticked ones. Darkness, speed, gap and offsets, per printer.",
    color: "var(--field-2)",
    node: <Shot name="pc-print" alt="The Print tab with a printer chosen from this PC and from other devices" />,
  },
  {
    name: "Devices",
    fact: "Every printer your account can reach, on this device or any other, with who is online right now.",
    color: "var(--field-4)",
    node: <Shot name="pc-devices" alt="The printer list, showing printers on this PC and on your other devices with online and offline status" />,
  },
  {
    name: "Team",
    fact: "Editors design the labels. Everyone else prints them, free of charge, on Team and above.",
    color: "var(--field-5)",
    node: <Shot name="pc-team" alt="The Team screen with people, roles and editor seats" />,
  },
];

/** The screenshot behind each feature, in order: loaded early, before the section is reached. */
const SHOTS = ["pc-designer", "pc-data", "pc-print", "pc-devices", "pc-team"];

export default function Showcase() {
  const [i, setI] = useState(0);
  const cur = items[i];
  const track = useRef<HTMLDivElement>(null);

  // On wide screens the section stays pinned while you scroll, and the scroll position picks the feature.
  useEffect(() => {
    const wide = window.matchMedia("(min-width: 821px)");
    const onScroll = () => {
      const el = track.current;
      if (!el || !wide.matches) return;
      const r = el.getBoundingClientRect();
      const span = r.height - window.innerHeight;
      if (span <= 0) return;
      const p = Math.min(1, Math.max(0, -r.top / span));
      setI(Math.min(items.length - 1, Math.floor(p * items.length)));
    };
    onScroll();
    window.addEventListener("scroll", onScroll, { passive: true });
    window.addEventListener("resize", onScroll);
    return () => {
      window.removeEventListener("scroll", onScroll);
      window.removeEventListener("resize", onScroll);
    };
  }, []);

  // When the tab row scrolls sideways (phones), keep the selected tab in view. Only the row
  // scrolls: never the page, which on wide screens is what picks the tab.
  const names = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const row = names.current;
    const tab = row?.children[i] as HTMLElement | undefined;
    if (!row || !tab || row.scrollWidth <= row.clientWidth) return;
    row.scrollTo({ left: tab.offsetLeft - row.offsetLeft - 16, behavior: "smooth" });
  }, [i]);

  // Phones: the features advance on their own while the section is on screen, until the visitor
  // takes over (a tap, a swipe of the tab row, a key) or presses Pause. Never with reduced motion.
  const [auto, setAuto] = useState(true);
  const [phone, setPhone] = useState(false);
  const [seen, setSeen] = useState(false);
  useEffect(() => {
    const narrow = window.matchMedia("(max-width: 820px)");
    const calm = window.matchMedia("(prefers-reduced-motion: reduce)");
    const update = () => {
      setPhone(narrow.matches);
      if (calm.matches) setAuto(false);
    };
    update();
    narrow.addEventListener("change", update);
    calm.addEventListener("change", update);
    return () => {
      narrow.removeEventListener("change", update);
      calm.removeEventListener("change", update);
    };
  }, []);
  // Visible: run the timer. Near (within a screen or so): load every screenshot early, so each
  // feature appears at once instead of loading when it comes up.
  useEffect(() => {
    const el = track.current;
    if (!el) return;
    const near = new IntersectionObserver(
      ([e]) => {
        if (!e.isIntersecting) return;
        for (const s of SHOTS) new Image().src = `/shots/${s}.png`;
        near.disconnect();
      },
      { rootMargin: "1000px 0px" },
    );
    const vis = new IntersectionObserver(([e]) => setSeen(e.isIntersecting), { threshold: 0.4 });
    near.observe(el);
    vis.observe(el);
    return () => {
      near.disconnect();
      vis.disconnect();
    };
  }, []);
  const playing = phone && auto && seen;
  useEffect(() => {
    if (!playing) return;
    const t = setInterval(() => setI((k) => (k + 1) % items.length), 3500);
    return () => clearInterval(t);
  }, [playing]);

  const pick = (k: number) => {
    setAuto(false);
    const el = track.current;
    if (el && window.matchMedia("(min-width: 821px)").matches) {
      const top = el.getBoundingClientRect().top + window.scrollY;
      const span = el.offsetHeight - window.innerHeight;
      window.scrollTo({ top: top + ((k + 0.5) / items.length) * span, behavior: "smooth" });
    } else setI(k);
  };

  return (
    <div className="showcase-track" ref={track}>
    <section className="showcase" aria-labelledby="show-h">
      <div className="showcase-list">
        <h2 id="show-h" className="showcase-h">
          What it does
        </h2>
        <div role="tablist" aria-label="Product areas" className="showcase-names" ref={names} onTouchStart={() => setAuto(false)}>
          {items.map((it, k) => (
            <button
              key={it.name}
              role="tab"
              id={`tab-${k}`}
              aria-selected={k === i}
              aria-controls="show-panel"
              className={k === i ? "on" : ""}
              onClick={() => pick(k)}
              onKeyDown={(e) => {
                setAuto(false);
                if (e.key === "ArrowDown" || e.key === "ArrowRight") setI((i + 1) % items.length);
                if (e.key === "ArrowUp" || e.key === "ArrowLeft") setI((i + items.length - 1) % items.length);
              }}
            >
              {it.name}
            </button>
          ))}
        </div>
        {phone && (
          <button type="button" className="showcase-auto" aria-pressed={!auto} onClick={() => setAuto(!auto)}>
            {auto ? "Pause" : "Play"}
          </button>
        )}
      </div>
      <div className="showcase-stage" id="show-panel" role="tabpanel" aria-labelledby={`tab-${i}`}>
        <div className="stage-field" style={{ background: cur.color }} />
        <div className="stage-object" key={i}>
          {cur.node}
        </div>
        <p className="stage-fact">{cur.fact}</p>
      </div>
    </section>
    </div>
  );
}
