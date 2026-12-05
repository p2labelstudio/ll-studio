import type { Metadata, Viewport } from "next";
import "./globals.css";
import SiteNav from "@/components/SiteNav";
import SiteFooter from "@/components/SiteFooter";
import RevealRoot from "@/components/RevealRoot";
import SmoothScroll from "@/components/SmoothScroll";
import Analytics from "@/components/Analytics";
import { CurrencyProvider } from "@/lib/currency";

export const metadata: Metadata = {
  title: {
    default: "LL Studio: design labels once, print them from anywhere",
    template: "%s · LL Studio",
  },
  description:
    "Label design and printing software for Windows, Linux and Android. Your labels, data and printers sync across every device, so you can print from anywhere to any printer. Plans from free to enterprise.",
  metadataBase: new URL(process.env.NEXT_PUBLIC_SITE_URL ?? "https://p2label.com"),
  // Each page names its own address as canonical, so www or ?query copies are not indexed apart.
  alternates: { canonical: "./" },
  openGraph: {
    title: "LL Studio: print labels from anywhere",
    description: "Design on your PC or phone. Print to any printer on any of your devices.",
    type: "website",
  },
};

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
        <RevealRoot />
        <SmoothScroll />
        <Analytics />
      </body>
    </html>
  );
}
