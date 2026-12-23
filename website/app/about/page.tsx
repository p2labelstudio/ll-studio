import type { Metadata } from "next";
import Link from "next/link";
import PageHead from "@/components/PageHead";
import CtaBand from "@/components/CtaBand";
import { JsonLd, crumbs } from "@/lib/seo";
import { FOUNDERS } from "@/lib/site";

export const metadata: Metadata = {
  title: "About us: why we built LL Studio",
  description:
    "Suvam Sinha and Akash Paul built LL Studio in Kolkata because their own small business, Lumevo, needed labels and could not pay BarTender’s fees.",
};

export default function About() {
  return (
    <>
      <JsonLd data={crumbs(["About us", "/about"])} />
      <PageHead
        title="We needed labels. So we built the tool."
        lead="LL Studio is made by two people in Kolkata, India. It began as the software our own small business could not afford to buy."
        color="var(--field-2)"
      />

      <section className="band" aria-labelledby="ab-story">
        <h2 id="ab-story" className="h2" data-rv>
          Our story
        </h2>
        <div className="prose" style={{ marginTop: 36 }} data-rv>
          <p>
            We were running a small business, Lumevo, and everything that left our hands needed a label: a name, a code, a
            barcode. None of it was complicated. It just had to be right, and it had to be done every day.
          </p>
          <p>
            BarTender is the name everyone in labelling knows, and it is a capable program. For a business our size, though, its
            fees were more than we could pay. We were not asking for much: draw a label, fill it from a spreadsheet, and print it
            on the printer we already had. Paying that much to put a name and a barcode on a sticker made no sense for us.
          </p>
          <p>
            So we wrote our own. The first job was simply to get our own labels out. Then daily work kept showing us what was
            still missing. The printer was plugged into one computer while the person packing stood somewhere else. A label made
            on the PC could not be opened on a phone. Old label files were sitting there, and nobody wanted to draw them again.
          </p>
          <p>
            Each of those became part of LL Studio: <Link href="/print-anywhere">printing from any device to any printer</Link>, an{" "}
            <Link href="/download">Android app</Link>, and{" "}
            <Link href="/blog/bartender-alternative-open-btw-files">opening BarTender files</Link>.
          </p>
          <p>
            Today LL Studio prints the labels for Lumevo’s everyday work. We released it for everyone in the position we were in:
            the shop, the workshop, the seller packing orders at the kitchen table. There is a{" "}
            <Link href="/pricing">free plan</Link>, paid plans are priced by printers and editors, people who only press Print are
            free from Team upwards, and the community edition is open source, so you can{" "}
            <Link href="/self-host">run it on your own server</Link>.
          </p>
        </div>
      </section>

      <section className="band on-field" style={{ background: "var(--field-3)" }} aria-labelledby="ab-team">
        <h2 id="ab-team" className="h2" data-rv>
          Founders
        </h2>
        <ul className="row-list" style={{ marginTop: 40 }}>
          {FOUNDERS.map((f) => (
            <li key={f.name} data-rv>
              <h3>{f.name}</h3>
              <p>
                Co-founder, Kolkata.
                {f.url && (
                  <>
                    {" "}
                    <a href={f.url} className="link" style={{ color: "#000" }}>
                      {new URL(f.url).host}
                    </a>
                  </>
                )}
              </p>
            </li>
          ))}
        </ul>
        <p className="body" style={{ marginTop: 40 }} data-rv>
          Using LL Studio, or thinking about it?{" "}
          <Link href="/contact" className="link" style={{ color: "#000" }}>
            Write to us
          </Link>
          . A person answers.
        </p>
      </section>

      <CtaBand />
    </>
  );
}
