import type { Metadata } from "next";
import Link from "next/link";
import PageHead from "@/components/PageHead";
import CtaBand from "@/components/CtaBand";
import Shot from "@/components/Shot";
import FaqCards, { type Faq } from "@/components/FaqCards";
import { JsonLd, appSchema, crumbs, faqSchema } from "@/lib/seo";

export const metadata: Metadata = {
  title: "Barcode label software and barcode printing app",
  description:
    "Design and print barcode labels on Windows, Linux and Android: Code 128, EAN-13, UPC-A, QR, Data Matrix and more, with serial numbers and data from Excel or CSV. Free to start.",
};

const faq: Faq[] = [
  {
    tab: "Types",
    q: "Which barcode types can I print?",
    a: "Code 128, Code 39, Code 93, ITF-25, ITF-14, EAN-13, EAN-8, UPC-A, UPC-E and Codabar, plus the 2D codes QR, Data Matrix, PDF417 and Aztec. Each can show its human-readable text under the bars.",
  },
  {
    tab: "Serials",
    q: "Can it print barcodes with running serial numbers?",
    a: "Yes. A serial counter goes up by any step on every label, with leading zeros and any prefix, so you can print 0001 to 1000 in one job, barcode and text together.",
  },
  {
    tab: "Excel",
    q: "Can the barcodes come from a spreadsheet?",
    a: (
      <>
        Yes. Import Excel, CSV or ODS, then put a column into the barcode. Each row becomes one label.{" "}
        <Link href="/print-labels-from-excel" className="link">
          How printing from Excel and CSV works
        </Link>
        .
      </>
    ),
  },
  {
    tab: "Printers",
    q: "Which barcode printers does it work with?",
    a: (
      <>
        Any printer with a Windows driver, and thermal label printers that speak TSPL, ZPL or ESC/POS, plus Dothantech printers,
        directly.{" "}
        <Link href="/printers" className="link">
          See the printer list
        </Link>
        .
      </>
    ),
  },
  {
    tab: "Phone",
    q: "Is there a barcode printing app for the phone?",
    a: "Yes, on Android 8.0 and newer. Design or open a label, print it over Bluetooth, USB or the network, or scan a barcode with the camera to jump to that product's record.",
  },
  {
    tab: "Price",
    q: "Is it free?",
    a: "The Free plan prints from two computers or phones, on any number of printers, with three templates and no time limit. Paid plans add unlimited templates, cloud sync and more computers and phones that print, and every new account gets 14 days of Business first.",
  },
];

export default function BarcodeLabels() {
  return (
    <>
      <JsonLd data={[appSchema, faqSchema(faq), crumbs(["Barcode label software", "/barcode-label-software"])]} />
      <PageHead
        title="Barcode label software, on your PC and phone."
        lead="Design a barcode label once, then print one, a thousand serials, or a label for every row of your product list. On Windows, Linux and Android."
        color="var(--field-3)"
      >
        <Link href="/download" className="btn">
          Download free
        </Link>
        <Link href="/features" className="btn btn-ghost">
          All features
        </Link>
      </PageHead>

      <section className="band" aria-labelledby="b-codes">
        <h2 id="b-codes" className="h2" data-rv>
          Every barcode a shelf, a box or a parcel needs.
        </h2>
        <div className="cols">
          <div className="col-a" data-rv>
            <Shot name="pc-designer" alt="The LL Studio designer with a product label open and its barcode selected" />
          </div>
          <div className="col-b">
            <ul className="row-list">
              <li data-rv>
                <h3>1D barcodes</h3>
                <p>Code 128, Code 39, Code 93, ITF-25, ITF-14, EAN-13, EAN-8, UPC-A, UPC-E and Codabar, for retail, cartons and stock.</p>
              </li>
              <li data-rv>
                <h3>2D codes</h3>
                <p>QR codes, Data Matrix, PDF417 and Aztec, for links, product details, small parts and tickets.</p>
              </li>
              <li data-rv>
                <h3>Around the barcode</h3>
                <p>Text, prices, logos, images, borders, dates and tables on the same label, with human-readable text under the bars.</p>
              </li>
            </ul>
          </div>
        </div>
      </section>

      <section className="band on-field" style={{ background: "var(--field-1)" }} aria-labelledby="b-many">
        <h2 id="b-many" className="h2" data-rv>
          One label, or ten thousand.
        </h2>
        <ul className="row-list">
          <li data-rv>
            <h3>Serial numbers</h3>
            <div>
              <p>A counter that moves by any step on every label, with leading zeros and any prefix. The barcode and the printed number always match.</p>
            </div>
          </li>
          <li data-rv>
            <h3>From your product list</h3>
            <div>
              <p>
                Import Excel, CSV or ODS, or query a database, and put any column into the barcode. Each record prints as its own label.{" "}
                <Link href="/database-label-printing" className="link">
                  Labels from a database
                </Link>
                .
              </p>
            </div>
          </li>
          <li data-rv>
            <h3>Dates that move</h3>
            <div>
              <p>Packed-on and best-before dates such as thirty days from today, worked out at print time.</p>
            </div>
          </li>
          <li data-rv>
            <h3>Pick what prints</h3>
            <div>
              <p>All records, a range, the ticked ones, or one at a time at the packing table.</p>
            </div>
          </li>
        </ul>
      </section>

      <section className="band" aria-labelledby="b-print">
        <h2 id="b-print" className="h2" data-rv>
          Prints sharp on thermal label printers.
        </h2>
        <ul className="row-list">
          <li data-rv>
            <h3>Thermal printers directly</h3>
            <div>
              <p>
                TSPL, ZPL and ESC/POS printers, and Dothantech printers, over USB, Bluetooth or the network, with darkness, speed and
                gap saved per printer.{" "}
                <Link href="/printers" className="link">
                  Supported printers
                </Link>
                .
              </p>
            </div>
          </li>
          <li data-rv>
            <h3>Any Windows printer</h3>
            <div>
              <p>Office and label printers with a Windows driver print too, and you can save any label as a PDF.</p>
            </div>
          </li>
          <li data-rv>
            <h3>From another device</h3>
            <div>
              <p>
                Press Print on your phone and the barcode label comes out of the printer on your shop PC.{" "}
                <Link href="/print-anywhere" className="link">
                  How print from anywhere works
                </Link>
                .
              </p>
            </div>
          </li>
          <li data-rv>
            <h3>Bring your old labels</h3>
            <div>
              <p>Opens BarTender (.btw) and WePrint or Weida (.wdfx) files, so you do not start again.</p>
            </div>
          </li>
        </ul>
      </section>

      <section className="faq" aria-labelledby="b-faq">
        <h2 id="b-faq" className="h2" data-rv>
          Barcode questions
        </h2>
        <FaqCards items={faq} id="barcode-faq" />
      </section>

      <CtaBand line="Download LL Studio and print your first barcode label in minutes. Free to start." />
    </>
  );
}
