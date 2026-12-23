import Link from "next/link";
import NxgnBadge from "@/components/NxgnBadge";
import { LISTINGS, REPO, REVIEW } from "@/lib/site";

const cols = [
  {
    title: "Product",
    links: [
      ["Features", "/features"],
      ["Print anywhere", "/print-anywhere"],
      ["Barcode labels", "/barcode-label-software"],
      ["Labels from Excel and CSV", "/print-labels-from-excel"],
      ["Labels from a database", "/database-label-printing"],
      ["Supported printers", "/printers"],
      ["Download", "/download"],
      ["What's new", "/changelog"],
      ["Blog", "/blog"],
    ],
  },
  {
    title: "Plans",
    links: [
      ["Pricing", "/pricing"],
      ["For organisations", "/enterprise"],
      ["Start the 14-day trial", "/download"],
    ],
  },
  {
    title: "Open source",
    links: [
      ["Developer docs", "/docs"],
      ["Run your own server", "/self-host"],
      ["Build from source", "/docs/build"],
      ["Source code on GitHub", REPO],
    ],
  },
  {
    title: "Company",
    links: [
      ["About us", "/about"],
      ["Contact", "/contact"],
      ["Support", "/contact?topic=support"],
      ["Security", "/security"],
      ["Privacy", "/privacy"],
      ["Terms", "/terms"],
      ["Refund policy", "/refund-policy"],
    ],
  },
];

/** The wordmark built as blocks: every letter knocked out of its own solid label. */
const letters = [
  { c: "L", bg: "var(--field-1)", h: 100 },
  { c: "L", bg: "var(--field-2)", h: 78 },
  { c: "S", bg: "var(--field-3)", h: 92 },
  { c: "t", bg: "var(--field-4)", h: 66 },
  { c: "u", bg: "var(--field-5)", h: 84 },
  { c: "d", bg: "var(--field-1)", h: 100 },
  { c: "i", bg: "var(--field-2)", h: 72 },
  { c: "o", bg: "var(--field-3)", h: 88 },
];

export default function SiteFooter() {
  return (
    <footer className="footer">
      <div className="footer-mark" aria-hidden="true">
        {letters.map((l, i) => (
          <span key={i} style={{ background: l.bg, height: `${l.h}%` }}>
            <b>{l.c}</b>
          </span>
        ))}
      </div>
      <div className="footer-grid">
        {cols.map((col) => (
          <div key={col.title}>
            <h2 className="footer-h">{col.title}</h2>
            <ul>
              {col.links.map(([label, href]) => (
                <li key={label}>
                  <Link href={href}>{label}</Link>
                </li>
              ))}
            </ul>
          </div>
        ))}
        <div className="footer-contact">
          <h2 className="footer-h">Say hello</h2>
          <p>
            Questions before you subscribe? <Link href="/contact">Write to us</Link> and a person answers.
          </p>
          <p className="footer-review">
            Using LL Studio? Review it on <a href={REVIEW.g2}>G2</a> or <a href={REVIEW.capterra}>Capterra</a>.
          </p>
          <h2 className="footer-h footer-h-gap">Find us on</h2>
          <ul className="footer-inline">
            {LISTINGS.map(([name, url]) => (
              <li key={name}>
                <a href={url}>{name}</a>
              </li>
            ))}
          </ul>
          <div className="footer-badges">
            <a href="https://postyourstartup.com/startup/ll-studio?ref=badge" target="_blank" rel="noopener">
              <img
                src="https://postyourstartup.com/api/badge/ll-studio?theme=dark"
                alt="Featured on PostYourStartup"
                width={185}
                height={48}
                loading="lazy"
                decoding="async"
              />
            </a>
            <NxgnBadge />
          </div>
        </div>
      </div>
      <div className="footer-last">
        <p>© {new Date().getFullYear()} LL Studio. Windows 10/11, Linux and Android 8.0+. macOS and iOS coming soon.</p>
        <Link href="/download" className="btn btn-small">
          Try it free
        </Link>
      </div>
    </footer>
  );
}
