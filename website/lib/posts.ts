// The blog's articles, newest first. Each one also has its page at app/blog/<slug>/page.tsx;
// this list feeds the blog index, the RSS feed and each article's header and metadata.
// A post dated in the future is held back: builds leave it out of the blog, the feed and the
// sitemap, and its page answers 404 (scripts/hold-scheduled-posts.mjs),
// until a build on or after that day (UTC). The Website workflow deploys on the morning a post is due.
export type Post = {
  slug: string;
  title: string;
  description: string;
  /** ISO date it was published, or is to be published. */
  date: string;
  /** Short topic shown on the card. */
  topic: string;
};

const all: Post[] = [
  {
    slug: "how-to-design-a-label",
    title: "How to design a label in LL Studio, step by step",
    description:
      "Design a product label from a blank page: text, a barcode, a QR code, a photo, a table and a date. Then fill it from a spreadsheet, or make it on your phone. With a 6-minute video.",
    date: "2027-01-01",
    topic: "Guide",
  },
  {
    slug: "ll-studio-vs-bartender",
    title: "LL Studio vs BarTender: an honest comparison",
    description:
      "Price, platforms, data, RFID and integrations compared, including where BarTender is the better choice and where LL Studio is.",
    date: "2026-12-23",
    topic: "Comparison",
  },
  {
    slug: "how-to-print-labels-from-excel",
    title: "How to print labels from Excel, one label per row",
    description:
      "A step-by-step guide to turning an Excel or CSV sheet into labels: import the file, put its columns into text and barcodes, and print every row or just the ones you need.",
    date: "2026-12-07",
    topic: "Guide",
  },
  {
    slug: "barcode-labels-on-tsc-xprinter-thermal-printer",
    title: "Printing barcode labels on a TSC or Xprinter thermal printer",
    description:
      "Set up a TSPL thermal label printer such as TSC, Xprinter or 4BARCODE, design a barcode label at the right size, and get the first label to line up.",
    date: "2026-12-07",
    topic: "Guide",
  },
  {
    slug: "bartender-alternative-open-btw-files",
    title: "Moving from BarTender? Open your .btw files in LL Studio",
    description:
      "What happens when you open a BarTender .btw label in LL Studio: what comes across, what to check, and how to keep printing the same labels on Windows, Linux and Android.",
    date: "2026-12-07",
    topic: "Switching",
  },
];

// The day this build counts as. POSTS_AS_OF=2027-01-01 previews a later day; `next dev` shows everything.
const today = process.env.NODE_ENV === "development" ? "9999-12-31" : process.env.POSTS_AS_OF || new Date().toISOString().slice(0, 10);

/** The posts that are out, newest first. */
export const posts = all.filter((p) => p.date <= today);

/** Written, but not out yet. */
export const scheduled = all.filter((p) => p.date > today);

export const dueToday = all.filter((p) => p.date === today);

export const post = (slug: string): Post => {
  const p = all.find((x) => x.slug === slug);
  if (!p) throw new Error(`No blog post "${slug}" in lib/posts.ts`);
  return p;
};
