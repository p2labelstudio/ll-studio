import { isValidElement, type ReactNode } from "react";
import type { Faq } from "@/components/FaqCards";

export const SITE = (process.env.NEXT_PUBLIC_SITE_URL ?? "https://p2label.com").replace(/\/$/, "");

/** Structured data for search engines, as one JSON-LD script. "<" is escaped so text can never close the tag. */
export function JsonLd({ data }: { data: object }) {
  return <script type="application/ld+json" dangerouslySetInnerHTML={{ __html: JSON.stringify(data).replace(/</g, "\\u003c") }} />;
}

/** The plain text of a FAQ answer, which may hold links and other markup. */
export function plainText(node: ReactNode): string {
  if (node === null || node === undefined || typeof node === "boolean") return "";
  if (typeof node === "string" || typeof node === "number") return String(node);
  if (Array.isArray(node)) return node.map(plainText).join("");
  if (isValidElement<{ children?: ReactNode }>(node)) return plainText(node.props.children);
  return "";
}

/** FAQPage structured data for the questions a page shows. */
export function faqSchema(items: Faq[]) {
  return {
    "@context": "https://schema.org",
    "@type": "FAQPage",
    mainEntity: items.map((it) => ({
      "@type": "Question",
      name: it.q,
      acceptedAnswer: { "@type": "Answer", text: plainText(it.a).replace(/\s+/g, " ").trim() },
    })),
  };
}

/** Breadcrumbs from the home page to one page. */
export function crumbs(...trail: [name: string, path: string][]) {
  return {
    "@context": "https://schema.org",
    "@type": "BreadcrumbList",
    itemListElement: [["Home", "/"] as [string, string], ...trail].map(([name, path], i) => ({
      "@type": "ListItem",
      position: i + 1,
      name,
      item: path === "/" ? `${SITE}/` : `${SITE}${path}`,
    })),
  };
}

/** The app itself: what it is, where it runs, and that it can be had free. */
export const appSchema = {
  "@context": "https://schema.org",
  "@type": "SoftwareApplication",
  name: "LL Studio",
  url: `${SITE}/`,
  applicationCategory: "BusinessApplication",
  applicationSubCategory: "Label design and printing software",
  operatingSystem: "Windows 10, Windows 11, Linux, Android 8.0+",
  description:
    "Label design and printing software. Barcodes and QR codes, labels from Excel, CSV and databases, and printing to any of your printers from any device.",
  downloadUrl: `${SITE}/download`,
  screenshot: `${SITE}/shots/pc-designer.png`,
  featureList: [
    "Label designer with text, images, shapes and tables",
    "Barcodes: Code 128, Code 39, Code 93, ITF-14, EAN-13, EAN-8, UPC-A, UPC-E, Codabar, Data Matrix, PDF417, Aztec and QR",
    "Print labels from Excel, CSV, ODS and TXT files",
    "Print labels from SQL Server, MySQL, PostgreSQL and SQLite over ODBC",
    "Serial numbers and dates on every label",
    "Thermal printers: TSPL, ZPL, ESC/POS and Dothantech, plus any Windows printer",
    "Print to a printer on another device",
  ],
  offers: { "@type": "Offer", price: "0", priceCurrency: "USD", description: "Free plan; paid plans from $9 a month" },
  publisher: { "@type": "Organization", name: "LL Studio", url: `${SITE}/` },
};
