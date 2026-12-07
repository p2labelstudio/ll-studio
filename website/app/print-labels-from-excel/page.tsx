import type { Metadata } from "next";
import Link from "next/link";
import PageHead from "@/components/PageHead";
import CtaBand from "@/components/CtaBand";
import Shot from "@/components/Shot";
import FaqCards, { type Faq } from "@/components/FaqCards";
import { JsonLd, appSchema, crumbs, faqSchema } from "@/lib/seo";

export const metadata: Metadata = {
  title: "Print labels from Excel and CSV",
  description:
    "Turn an Excel, CSV or ODS file into labels: one label per row, with columns in text, barcodes and QR codes, serial numbers and dates. Up to 10,000 rows, on Windows, Linux and Android.",
};

const faq: Faq[] = [
  {
    tab: "Files",
    q: "Which files can I print labels from?",
    a: "Excel (XLSX and XLS), CSV, OpenDocument spreadsheets (ODS) and TXT. If a workbook has several sheets, you pick the one to use.",
  },
  {
    tab: "Size",
    q: "How many rows can one file have?",
    a: "Up to 10,000 rows and 100 columns. The first row is the column names you put into the label.",
  },
  {
    tab: "Columns",
    q: "Where can a column go on the label?",
    a: "Into any text, barcode or QR code, mixed with your own words, such as \"MRP {{Price}}\" or a link built from a product code.",
  },
  {
    tab: "Choose",
    q: "Do I have to print every row?",
    a: "No. Print the current record, all of them, a range, or only the rows you tick. On the phone you can search the data, or scan a barcode to jump to its row.",
  },
  {
    tab: "Live",
    q: "Can labels follow a Google Sheet that keeps changing?",
    a: (
      <>
        Yes, on Business and above: an owner adds a Google Sheet or a CSV link once, and the service keeps it fresh for everyone on the team.{" "}
        <Link href="/pricing" className="link">
          Compare plans
        </Link>
        .
      </>
    ),
  },
  {
    tab: "Mail merge",
    q: "Is this like mail merge in Word?",
    a: "It works the same way, but for label printers: one record per label on a roll, sized to your stock, instead of a sheet of address labels in a word processor.",
  },
];

export default function ExcelLabels() {
  return (
    <>
      <JsonLd data={[appSchema, faqSchema(faq), crumbs(["Print labels from Excel and CSV", "/print-labels-from-excel"])]} />
      <PageHead
        title="Print labels from Excel and CSV."
        lead="Open your spreadsheet, drop its columns into the label, and every row prints as its own label: names, prices, barcodes and QR codes included."
        color="var(--field-5)"
      >
        <Link href="/download" className="btn">
          Download free
        </Link>
        <Link href="/features" className="btn btn-ghost">
          All features
        </Link>
      </PageHead>

      <section className="band" aria-labelledby="x-how">
        <h2 id="x-how" className="h2" data-rv>
          Three steps from sheet to labels.
        </h2>
        <div className="cols">
          <div className="col-a">
            <ol className="row-list">
              <li data-rv>
                <h3>1. Import</h3>
                <p>Open an Excel (XLSX or XLS), CSV, ODS or TXT file in the Data tab. LL Studio reads the column names from the first row.</p>
              </li>
              <li data-rv>
                <h3>2. Insert columns</h3>
                <p>Put any column into a text box, a barcode or a QR code, alone or with your own words around it.</p>
              </li>
              <li data-rv>
                <h3>3. Print</h3>
                <p>Print all records, a range, or the ones you tick. Each row is one label, on any printer you own.</p>
              </li>
            </ol>
          </div>
          <div className="col-b" data-rv>
            <Shot name="pc-data" alt="The Data tab with a products spreadsheet loaded and three records ticked" />
          </div>
        </div>
      </section>

      <section className="band on-field" style={{ background: "var(--field-2)" }} aria-labelledby="x-more">
        <h2 id="x-more" className="h2" data-rv>
          More than a mail merge.
        </h2>
        <ul className="row-list">
          <li data-rv>
            <h3>Serials and dates</h3>
            <div>
              <p>Add a running serial number or a date that moves, such as thirty days from today, next to the data from your sheet.</p>
            </div>
          </li>
          <li data-rv>
            <h3>Barcodes from data</h3>
            <div>
              <p>
                Product codes become Code 128, EAN-13, UPC-A or QR codes on every label.{" "}
                <Link href="/barcode-label-software" className="link">
                  Barcode label software
                </Link>
                .
              </p>
            </div>
          </li>
          <li data-rv>
            <h3>Type at print time</h3>
            <div>
              <p>Leave a field to fill in when you press Print, such as a batch number or a weight.</p>
            </div>
          </li>
          <li data-rv>
            <h3>Your data files follow you</h3>
            <div>
              <p>A sheet you printed from on the PC shows up on your phone too, with cloud sync on Solo and above.</p>
            </div>
          </li>
          <li data-rv>
            <h3>From a database instead</h3>
            <div>
              <p>
                When the list lives in SQL Server, MySQL, PostgreSQL or SQLite, query it directly.{" "}
                <Link href="/database-label-printing" className="link">
                  Labels from a database
                </Link>
                .
              </p>
            </div>
          </li>
        </ul>
      </section>

      <section className="band" aria-labelledby="x-phone">
        <h2 id="x-phone" className="h2" data-rv>
          Excel to labels on the phone, too.
        </h2>
        <div className="cols">
          <div className="col-a">
            <ul className="row-list">
              <li data-rv>
                <h3>Android</h3>
                <p>Open a spreadsheet on the phone, search inside it, and print the record you need over Bluetooth, USB or the network.</p>
              </li>
              <li data-rv>
                <h3>Scan to find</h3>
                <p>Scan a product barcode with the camera to jump straight to its row.</p>
              </li>
            </ul>
          </div>
          <div className="col-b" data-rv>
            <Shot name="phone-data" alt="Labels from a spreadsheet in the LL Studio Android app" w={1080} h={2274} />
          </div>
        </div>
      </section>

      <section className="faq" aria-labelledby="x-faq">
        <h2 id="x-faq" className="h2" data-rv>
          Spreadsheet questions
        </h2>
        <FaqCards items={faq} id="excel-faq" />
      </section>

      <CtaBand line="Download LL Studio and print labels from your spreadsheet today. Free to start." />
    </>
  );
}
