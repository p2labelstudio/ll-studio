import type { Metadata, Viewport } from "next";
import "./globals.css";
import SiteNav from "@/components/SiteNav";
import SiteFooter from "@/components/SiteFooter";
import RevealRoot from "@/components/RevealRoot";
import SmoothScroll from "@/components/SmoothScroll";
import Analytics from "@/components/Analytics";
import LaunchBar from "@/components/LaunchBar";
import { CurrencyProvider } from "@/lib/currency";
import { JsonLd, SITE } from "@/lib/seo";
import { FOUNDERS, LISTINGS, REPO } from "@/lib/site";

export const metadata: Metadata = {
  title: {
    default: "LL Studio: label printing software for barcodes, Excel and CSV",
    template: "%s · LL Studio",
  },
  description:
    "Free label design and printing software for Windows, Linux and Android. Barcode and QR code labels, labels from Excel, CSV or a database, and printing to any of your printers from anywhere.",
  applicationName: "LL Studio",
  keywords: [
    "label printing software",
    "label design software",
    "barcode label software",
    "barcode printing app",
    "print labels from Excel",
    "print labels from CSV",
    "database label printing",
    "thermal label printer software",
    "QR code labels",
    "serial number labels",
  ],
  category: "software",
  metadataBase: new URL(SITE),
  // Each page names its own address as canonical, so www or ?query copies are not indexed apart.
  alternates: { canonical: "./" },
  // No og:title or og:description here: every page would inherit the home page's. Without them,
  // link previews use each page's own <title> and description.
  openGraph: {
    type: "website",
    siteName: "LL Studio",
    images: [{ url: "/og.png", width: 1200, height: 630, alt: "LL Studio: label printing software for barcodes, Excel, CSV and databases" }],
  },
  twitter: { card: "summary_large_image", images: ["/og.png"] },
};

const siteSchema = [
  {
    "@context": "https://schema.org",
    "@type": "Organization",
    name: "LL Studio",
    url: `${SITE}/`,
    logo: `${SITE}/icon-512.png`,
    founder: FOUNDERS.map((f) => ({ "@type": "Person", ...f })),
    sameAs: [REPO, ...LISTINGS.map(([, url]) => url)],
  },
  { "@context": "https://schema.org", "@type": "WebSite", name: "LL Studio", url: `${SITE}/` },
];

export const viewport: Viewport = {
  themeColor: "#000000",
  colorScheme: "dark",
};

export default function RootLayout({ children }: { children: React.ReactNode }) {
  return (
    <html lang="en" suppressHydrationWarning>
      <head>
        <link rel="preconnect" href="https://api.fontshare.com" />
        <link rel="preconnect" href="https://cdn.fontshare.com" crossOrigin="" />
        <link
          href="https://api.fontshare.com/v2/css?f[]=chillax@400,500,600&display=swap"
          rel="stylesheet"
        />
        <script
          dangerouslySetInnerHTML={{
            __html: "document.documentElement.classList.add('js')",
          }}
        />
      </head>
      <body>
        <a className="skip" href="#main">
          Skip to content
        </a>
        <CurrencyProvider>
          <SiteNav />
          <main id="main">{children}</main>
          <SiteFooter />
        </CurrencyProvider>
        <JsonLd data={siteSchema} />
        <LaunchBar />
        <RevealRoot />
        <SmoothScroll />
        <Analytics />
      </body>
    </html>
  );
}
