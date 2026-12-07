import type { Metadata } from "next";
import Link from "next/link";
import PageHead from "@/components/PageHead";
import CtaBand from "@/components/CtaBand";
import Shot from "@/components/Shot";
import FaqCards, { type Faq } from "@/components/FaqCards";
import { JsonLd, appSchema, crumbs, faqSchema } from "@/lib/seo";

export const metadata: Metadata = {
  title: "Print labels from a database: SQL Server, MySQL, PostgreSQL",
  description:
    "Label printing from SQL Server, MySQL, PostgreSQL or SQLite over ODBC, plus live Google Sheets, CSV links and Shopify orders. One label per record, with barcodes, serials and dates.",
};

const faq: Faq[] = [
  {
    tab: "Databases",
    q: "Which databases can it print labels from?",
    a: "Any database with an ODBC driver: SQL Server, MySQL, PostgreSQL and SQLite are the common ones. You give a connection string and a SELECT query, and the rows become records.",
  },
  {
    tab: "Safety",
    q: "Can it change my data?",
    a: "No. Only read-only SELECT queries run, and the result is a snapshot. Your username and password are not saved inside templates.",
  },
  {
    tab: "Size",
    q: "How many records can one query return?",
    a: "Up to 10,000 rows per load. Narrow the query with WHERE when you only need today's batch or one order.",
  },
  {
    tab: "Where",
    q: "Which devices can connect to a database?",
    a: "The Windows and Linux desktop apps, through the ODBC drivers installed on that computer. Phones print from spreadsheets and live data instead, or send to a printer on the PC.",
  },
  {
    tab: "Live data",
    q: "Can labels stay in step with a sheet or a shop?",
    a: (
      <>
        Yes, on Business and above. An owner adds Google Sheets, CSV links or a Shopify store once; the service keeps the rows fresh
        and everyone on the team prints from them.{" "}
        <Link href="/pricing" className="link">
          Compare plans
        </Link>
        .
      </>
    ),
  },
  {
    tab: "Files",
    q: "I only have an export. Does that work?",
    a: (
      <>
        Yes. Export to Excel or CSV and print from the file.{" "}
        <Link href="/print-labels-from-excel" className="link">
          Labels from Excel and CSV
        </Link>
        .
      </>
    ),
  },
];

export default function DatabaseLabels() {
  return (
    <>
      <JsonLd data={[appSchema, faqSchema(faq), crumbs(["Database label printing", "/database-label-printing"])]} />
      <PageHead
        title="Print labels straight from your database."
        lead="Connect to SQL Server, MySQL, PostgreSQL or SQLite, run a query, and print a label for every record it returns. No export, no copy and paste."
        color="var(--field-4)"
      >
        <Link href="/download" className="btn">
          Download free
        </Link>
        <Link href="/features" className="btn btn-ghost">
          All features
        </Link>
      </PageHead>

      <section className="band" aria-labelledby="d-how">
        <h2 id="d-how" className="h2" data-rv>
          A query in, labels out.
        </h2>
        <div className="cols">
          <div className="col-a">
            <ol className="row-list">
              <li data-rv>
                <h3>1. Connect</h3>
                <p>In the Data tab, choose Database and give an ODBC connection string for SQL Server, MySQL, PostgreSQL, SQLite or any other ODBC source.</p>
              </li>
              <li data-rv>
                <h3>2. Query</h3>
                <p>Write a SELECT, such as the products in today&apos;s delivery. It runs read-only and loads up to 10,000 rows.</p>
              </li>
              <li data-rv>
                <h3>3. Print</h3>
                <p>Put the columns into text, barcodes and QR codes, then print every record, a range or the ones you tick.</p>
              </li>
            </ol>
          </div>
          <div className="col-b" data-rv>
            <Shot name="pc-data" alt="The Data tab with records loaded and three of them ticked for printing" />
          </div>
        </div>
      </section>

      <section className="band on-field" style={{ background: "var(--field-1)" }} aria-labelledby="d-live">
        <h2 id="d-live" className="h2" data-rv>
          Live data for the whole team.
        </h2>
        <ul className="row-list">
          <li data-rv>
            <h3>Google Sheets and CSV links</h3>
            <div>
              <p>Add a sheet or a published CSV once. The service fetches it again on its own, so the counter staff always print today&apos;s prices.</p>
            </div>
          </li>
          <li data-rv>
            <h3>Shopify orders</h3>
            <div>
              <p>Connect a Shopify store and print labels for new orders without exporting them first.</p>
            </div>
          </li>
          <li data-rv>
            <h3>Who sees it</h3>
            <div>
              <p>Owners and admins add sources under Your plan, and everyone on the team can print from them. Live data comes with Business and Enterprise.</p>
            </div>
          </li>
        </ul>
      </section>

      <section className="band" aria-labelledby="d-uses">
        <h2 id="d-uses" className="h2" data-rv>
          Built for labels that change every day.
        </h2>
        <ul className="row-list">
          <li data-rv>
            <h3>Stock and shelf labels</h3>
            <div>
              <p>
                Codes, names and prices from your inventory system, with{" "}
                <Link href="/barcode-label-software" className="link">
                  barcodes
                </Link>{" "}
                that match.
              </p>
            </div>
          </li>
          <li data-rv>
            <h3>Batches and production</h3>
            <div>
              <p>Batch numbers, packed-on and expiry dates, and serial numbers on every label.</p>
            </div>
          </li>
          <li data-rv>
            <h3>Orders and dispatch</h3>
            <div>
              <p>
                One label per order line, printed at the packing table or sent to the printer in the warehouse.{" "}
                <Link href="/print-anywhere" className="link">
                  Print from anywhere
                </Link>
                .
              </p>
            </div>
          </li>
        </ul>
      </section>

      <section className="faq" aria-labelledby="d-faq">
        <h2 id="d-faq" className="h2" data-rv>
          Database questions
        </h2>
        <FaqCards items={faq} id="db-faq" />
      </section>

      <CtaBand line="Download LL Studio and print labels from your database. 14 days of Business free, no card needed." />
    </>
  );
}
