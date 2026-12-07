import Link from "next/link";
import HeroSceneLoader from "@/components/HeroSceneLoader";
import SendDemo from "@/components/SendDemo";
import Showcase from "@/components/Showcase";
import PlanPicker from "@/components/PlanPicker";
import { getPlans } from "@/lib/livePlans";
import FaqCards from "@/components/FaqCards";
import CtaBand from "@/components/CtaBand";
import { homeFaq } from "@/lib/faq";
import { JsonLd, SITE, appSchema, faqSchema } from "@/lib/seo";
import { TOUR } from "@/lib/site";

const tourSchema = {
  "@context": "https://schema.org",
  "@type": "VideoObject",
  name: "LL Studio: label printing software for barcodes, Excel and any printer",
  description:
    "A 55-second tour of LL Studio: barcodes, labels from Excel and databases, live data, printing from any device to any printer, the Android app, BarTender files and team plans.",
  thumbnailUrl: `${SITE}/media/ll-studio-tour.jpg`,
  uploadDate: "2026-12-07",
  duration: "PT55S",
  contentUrl: `${SITE}/media/ll-studio-tour.mp4`,
  embedUrl: `https://www.youtube.com/embed/${TOUR.id}`,
};

export default async function Home() {
  const plans = await getPlans();
  return (
    <>
      <JsonLd data={[appSchema, faqSchema(homeFaq), tourSchema]} />
      <section className="hero" aria-labelledby="hero-h">
        <HeroSceneLoader />
        <div className="hero-copy">
          <h1 id="hero-h">
            <span>Print labels</span>
            <span>from anywhere.</span>
          </h1>
          <p className="hero-sub">
            Label design and printing software for your PC and phone. Your labels, data and printers follow you, so any
            device can print to any printer you own.
          </p>
          <div className="hero-act">
            <Link href="/download" className="btn">
              Start 14 days free
            </Link>
            <Link href="/pricing" className="link">
              See plans
            </Link>
          </div>
        </div>
      </section>

      <section className="statement" aria-labelledby="st-h">
        <h2 id="st-h" className="sr-only">
          What LL Studio does
        </h2>
        <p className="big" data-rv>
          Design on your PC or phone
          <span className="slot s1">
            <span className="seg">PC</span>
            <span className="seg">Phone</span>
          </span>
          . Sync to every device
          <span className="slot s2">
            <i className="dot on" aria-hidden="true" /> Synced
          </span>
          . Print across the room or across town
          <span className="slot s3">
            <i className="dot on" aria-hidden="true" /> LD0801 · online
          </span>
          . Or print a thousand serials from a spreadsheet
          <span className="slot s4">
            <b>0001</b> to <b>1000</b>
          </span>
          .
        </p>
        <div className="statement-more" data-rv>
          <p>
            Most label software ties a printer to the computer it is plugged into. LL Studio ties it to your account, so the
            printer at the counter belongs to every device you sign in on.
          </p>
          <Link href="/features" className="btn">
            See everything it does
          </Link>
        </div>
      </section>

      <section className="tour" aria-labelledby="tour-h">
        <h2 id="tour-h" className="h2" data-rv>
          See it in 55 seconds.
        </h2>
        {/* Below the fold: loading="lazy" holds back even the poster until it is near the screen. */}
        <video
          className="tour-video"
          controls
          preload="none"
          width={1920}
          height={1080}
          poster="/media/ll-studio-tour.jpg"
          {...({ loading: "lazy" } as object)}
        >
          <source src="/media/ll-studio-tour.mp4" type="video/mp4" />
        </video>
        <p className="tour-alt">
          Also on <a href={TOUR.youtube}>YouTube</a>.
        </p>
      </section>

      <section className="route" aria-labelledby="route-h">
        <div className="route-copy">
          <h2 id="route-h" className="h2" data-rv>
            Press print here. It comes out there.
          </h2>
          <p className="lead" data-rv style={{ ["--d" as string]: "90ms" }}>
            The printer can be on a phone in the warehouse, a PC in the next building, or a counter you have never visited.
          </p>
        </div>
        <div className="route-demo" data-rv style={{ ["--d" as string]: "160ms" }}>
          <SendDemo />
        </div>
      </section>

      <Showcase />

      <section className="band" aria-labelledby="use-h">
        <h2 id="use-h" className="h2" data-rv>
          Start from what you print.
        </h2>
        <ul className="row-list">
          <li data-rv>
            <h3>
              <Link href="/barcode-label-software">Barcode labels</Link>
            </h3>
            <div>
              <p>Code 128, EAN-13, UPC-A, QR, Data Matrix and more, from one label to thousands of serials.</p>
            </div>
          </li>
          <li data-rv>
            <h3>
              <Link href="/print-labels-from-excel">Labels from Excel and CSV</Link>
            </h3>
            <div>
              <p>Every row of your spreadsheet becomes a label, with its columns in text, barcodes and QR codes.</p>
            </div>
          </li>
          <li data-rv>
            <h3>
              <Link href="/database-label-printing">Labels from a database</Link>
            </h3>
            <div>
              <p>Query SQL Server, MySQL, PostgreSQL or SQLite, or keep labels in step with a Google Sheet or a Shopify store.</p>
            </div>
          </li>
        </ul>
      </section>

      <section aria-labelledby="aud-h">
        <h2 id="aud-h" className="sr-only">
          Who it is for
        </h2>
        <div className="aud" style={{ background: "var(--field-1)" }}>
          <h3 data-rv>Solopreneurs</h3>
          <div data-rv style={{ ["--d" as string]: "90ms" }}>
            <p>Design at the desk, print from the phone at the stall. Free to start, $9 a month for sync and unlimited templates.</p>
          </div>
        </div>
        <div className="aud" style={{ background: "var(--field-3)" }}>
          <h3 data-rv>Small teams</h3>
          <div data-rv style={{ ["--d" as string]: "90ms" }}>
            <p>Three people design the labels. Everyone else only prints, and that is free. One template library, one set of printers.</p>
          </div>
        </div>
        <div className="aud" style={{ background: "var(--field-5)" }}>
          <h3 data-rv>Organisations</h3>
          <div data-rv style={{ ["--d" as string]: "90ms" }}>
            <p>Roles, a year of print history, API access and single sign-on, across every site and printer you run.</p>
          </div>
        </div>
      </section>

      <p className="used-by" data-rv>
        <b>In daily use at Lumevo,</b> where LL Studio prints the labels for everyday operations.
      </p>

      <section className="bar-sec" aria-labelledby="bar-h">
        <h2 id="bar-h" className="h2" data-rv>
          A few seconds from Print to paper.
        </h2>
        <div className="bar" data-rv>
          <div className="bar-seg" style={{ flex: "5 1 0", background: "var(--field-1)" }}>
            About 5 seconds
            <small>Your device sends the label.</small>
          </div>
          <div className="bar-seg" style={{ flex: "20 1 0", background: "var(--field-2)" }}>
            Up to 20 seconds
            <small>The other device picks it up.</small>
          </div>
          <div className="bar-seg" style={{ flex: "5 1 0", background: "var(--field-3)", minWidth: "12%" }}>
            A few seconds
            <small>It prints.</small>
          </div>
        </div>
        <div className="bar-clauses">
          <p style={{ flex: "5 1 0", minWidth: "12%" }}>First, your device sends the label.</p>
          <p style={{ flex: "20 1 0" }}>Next, the other device picks it up.</p>
          <p style={{ flex: "5 1 0", minWidth: "12%" }}>Then it prints.</p>
        </div>
        <p className="bar-note">
          <b>If the other device is offline,</b> the job waits up to 30 minutes for LL Studio to open there, then prints.
        </p>
      </section>

      <section aria-labelledby="plans-h">
        <h2 id="plans-h" className="sr-only">
          Plans
        </h2>
        <PlanPicker initial="solo" plans={plans} />
      </section>

      <section className="faq" aria-labelledby="faq-h">
        <h2 id="faq-h" className="h2" data-rv>
          Questions first
        </h2>
        <FaqCards items={homeFaq} id="home-faq" />
      </section>

      <CtaBand />
    </>
  );
}
