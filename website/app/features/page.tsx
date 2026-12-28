import type { Metadata } from "next";
import Link from "next/link";
import PageHead from "@/components/PageHead";
import CtaBand from "@/components/CtaBand";
import Shot from "@/components/Shot";

export const metadata: Metadata = {
  title: "Label designer features: barcodes, QR codes and data printing",
  description:
    "Label designer, barcodes and QR codes, spreadsheet and database printing, templates, clipart and fonts, on Windows, Linux and Android.",
};

export default function Features() {
  return (
    <>
      <PageHead
        title="Everything a label job needs."
        lead="A real designer, real data printing, and printing that is not tied to one computer."
        color="var(--field-1)"
      >
        <Link href="/download" className="btn">
          Start 14 days free
        </Link>
        <Link href="/pricing" className="btn btn-ghost">
          See plans
        </Link>
      </PageHead>

      <section className="band" aria-labelledby="f-design">
        <h2 id="f-design" className="h2" data-rv>
          Design
        </h2>
        <div className="cols">
          <div className="col-a" data-rv>
            <Shot name="pc-designer" alt="The LL Studio designer on Windows, with a jam label open and its barcode selected" />
          </div>
          <div className="col-b">
            <ul className="row-list">
              <li data-rv>
                <h3>Objects</h3>
                <p>Text, QR codes, barcodes, images, logos, shapes, lines, tables, date and time, and text on an arc.</p>
              </li>
              <li data-rv>
                <h3>Barcodes</h3>
                <p>
                  Code 128, Code 39, Code 93, ITF-25, ITF-14, EAN-13, EAN-8, UPC-A, UPC-E, Codabar, Data Matrix, PDF417, Aztec and
                  QR, with optional human-readable text.{" "}
                  <Link href="/barcode-label-software" className="link">
                    Barcode labels
                  </Link>
                  .
                </p>
              </li>
              <li data-rv>
                <h3>Shapes and borders</h3>
                <p>
                  Rectangles, rounded rectangles, ellipses, triangles, chevrons and arrows, and a set of borders: thin to thick,
                  dashed, dotted, double, rounded, pill, ticket notch and corners, boxed frames and more.
                </p>
              </li>
              <li data-rv>
                <h3>Editing</h3>
                <p>
                  Layers, group and ungroup, align and distribute, rotate, arrange, lock, copy and paste, undo and redo, zoom,
                  guides and snapping, and multi-up rolls such as four labels across.
                </p>
              </li>
            </ul>
          </div>
        </div>
      </section>

      <section className="band on-field" style={{ background: "var(--field-3)" }} aria-labelledby="f-data">
        <h2 id="f-data" className="h2" data-rv>
          Print from data
        </h2>
        <div className="cols">
          <div className="col-a">
            <ul className="row-list">
              <li data-rv>
                <h3>Bring your data</h3>
                <p>
                  Import CSV, Excel (XLSX and XLS), ODS and TXT, or connect to a database over ODBC, up to 10,000 rows.{" "}
                  <Link href="/print-labels-from-excel" className="link">
                    From Excel and CSV
                  </Link>{" "}
                  or{" "}
                  <Link href="/database-label-printing" className="link">
                    from a database
                  </Link>
                  .
                </p>
              </li>
              <li data-rv>
                <h3>Variable labels</h3>
                <p>
                  One label per record, with serial counters and dates that move by an offset, such as thirty days from today.
                  Or type values in at print time.
                </p>
              </li>
              <li data-rv>
                <h3>Pick what prints</h3>
                <p>Print this record, all of them, a range or just the ticked ones. On the phone, search inside your data or scan a barcode to jump to its record.</p>
              </li>
            </ul>
          </div>
          <div className="col-b" data-rv>
            <Shot name="pc-data" alt="The Data tab with a products spreadsheet loaded and three records ticked" />
          </div>
        </div>
      </section>

      <section className="band" aria-labelledby="f-print">
        <h2 id="f-print" className="h2" data-rv>
          Print
        </h2>
        <div className="cols">
          <div className="col-a" data-rv>
            <Shot name="pc-print" alt="The Print tab with a printer chosen from this PC and from other devices" />
          </div>
          <div className="col-b">
            <ul className="row-list">
              <li data-rv>
                <h3>Tuned per printer</h3>
                <p>Darkness, speed, label gap, offsets, scale and upside-down, saved for each printer. An alignment sheet gets the first label right.</p>
              </li>
              <li data-rv>
                <h3>One by one</h3>
                <p>Print a label, move to the next record, print again, for packing tables and counters.</p>
              </li>
              <li data-rv>
                <h3>Export</h3>
                <p>Save to PDF, or to a raw printer file.</p>
              </li>
              <li data-rv>
                <h3>From anywhere</h3>
                <p>
                  Send the job to a printer on any other device you own.{" "}
                  <Link href="/print-anywhere" className="link">
                    How print from anywhere works
                  </Link>
                  .
                </p>
              </li>
            </ul>
          </div>
        </div>
      </section>

      <section className="band on-field" style={{ background: "var(--field-5)" }} aria-labelledby="f-lib">
        <h2 id="f-lib" className="h2" data-rv>
          Templates and library
        </h2>
        <div className="cols">
          <div className="col-a">
        <ul className="row-list">
          <li data-rv>
            <h3>Ready-made templates</h3>
            <p>A catalogue by stock size, so you start from a label that already fits your roll.</p>
          </li>
          <li data-rv>
            <h3>Your own, in the cloud</h3>
            <p>Labels you save are on every device you sign in on. Keep one, or all new ones, on a single device if you prefer.</p>
          </li>
          <li data-rv>
            <h3>Open your old files</h3>
            <p>Opens WePrint and Weida (.wdfx) and BarTender (.btw) files, as well as our own formats.</p>
          </li>
          <li data-rv>
            <h3>Clipart, icons and fonts</h3>
            <p>A built-in icon and clipart library, and an online font library every device can download from.</p>
          </li>
        </ul>
          </div>
          <div className="col-b" data-rv>
            <Shot name="pc-templates" alt="The Templates tab with the ready-made template catalogue" />
          </div>
        </div>
      </section>

      <section className="band" aria-labelledby="f-phone">
        <h2 id="f-phone" className="h2" data-rv>
          On the phone
        </h2>
        {/* A grid; on phones a row that scrolls sideways, so it is focusable and named. */}
        <div className="phones" data-rv tabIndex={0} role="group" aria-label="The app on Android">
          {[
            ["phone-print", "Print panel: record, printer, what to print and quality"],
            ["phone-printers", "Printers on this phone and on your other devices"],
            ["phone-shipping", "A shipping label found and cropped from a marketplace PDF"],
            ["phone-data", "Labels from a spreadsheet"],
          ].map(([n, c]) => (
            <figure key={n}>
              <Shot name={n} alt={c} w={1080} h={2274} />
              <figcaption>{c}</figcaption>
            </figure>
          ))}
        </div>
        <ul className="row-list pad bg" style={{ marginTop: 48 }}>
          <li data-rv>
            <h3>Marketplace shipping labels</h3>
            <p>Print shipping labels from Amazon, Flipkart and Meesho PDFs, cropped to your label.</p>
          </li>
          <li data-rv>
            <h3>Any PDF page</h3>
            <p>Print a page of any PDF, cropped to the label size.</p>
          </li>
          <li data-rv>
            <h3>Excel to labels, serials, photos</h3>
            <p>Turn a sheet into labels, run serial numbers, or print photos with black-and-white controls: level, dither, brightness, contrast and invert.</p>
          </li>
          <li data-rv>
            <h3>Eleven Indian languages</h3>
            <p>Hindi, Bengali, Marathi, Tamil, Telugu, Gujarati, Kannada, Malayalam, Punjabi, Odia and Urdu, plus English.</p>
          </li>
        </ul>
      </section>

      <CtaBand />
    </>
  );
}
