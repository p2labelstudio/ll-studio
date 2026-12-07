import Link from "next/link";
import Article, { articleMetadata } from "@/components/Article";
import Shot from "@/components/Shot";

const slug = "how-to-print-labels-from-excel";
export const metadata = articleMetadata(slug);

export default function Post() {
  return (
    <Article slug={slug}>
      <p>
        You have a product list in Excel and a label printer on the desk. You want one label per row: the name, the price and a barcode, without
        typing anything twice. This is how to do it in LL Studio. The same steps work for CSV, OpenDocument (ODS) and plain text files.
      </p>

      <h2>1. Get the sheet ready</h2>
      <ul>
        <li>
          Put the column names in the <b>first row</b>: <code>Code</code>, <code>Name</code>, <code>Price</code>. These become the fields you
          drop into the label.
        </li>
        <li>One row per label. If you need three labels of one product, set <b>Copies</b> when you print: it means copies of each record.</li>
        <li>Keep each column one kind of thing. A barcode column should hold only the code, with no spaces or notes.</li>
        <li>A file can have up to 10,000 rows and 100 columns. Larger lists are usually better split by day, batch or shelf anyway.</li>
      </ul>

      <h2>2. Import it</h2>
      <p>
        Open your label in LL Studio, go to the <b>Data</b> tab on the right and choose <b>Import CSV or Excel…</b>. Pick the file. If the
        workbook has several sheets, choose the one with your list. The records appear in a table, and the label preview now shows the first
        row.
      </p>
      <Shot name="pc-data" alt="The Data tab with a products spreadsheet loaded and three records ticked" />

      <h2>3. Put the columns into the label</h2>
      <p>
        Select a text box, barcode or QR code on the label. Under its content you will see an <b>Insert</b> row with a button for every column.
        Click one and the field goes in, written as <code>{"{{Name}}"}</code>. You can mix fields with your own words:
      </p>
      <ul>
        <li>
          A price line: <code>{"MRP ₹{{Price}}"}</code>
        </li>
        <li>
          A barcode that holds only the code: <code>{"{{Code}}"}</code>
        </li>
        <li>
          A QR code that opens the product page: <code>{"https://example.com/p/{{Code}}"}</code>
        </li>
      </ul>
      <p>
        Step through the records to check that long names still fit. If one does not, make the text box wider or tick <b>Shrink long lines to fit</b>.
      </p>

      <h2>4. Add serial numbers and dates if you need them</h2>
      <p>
        Next to the data you can add a counter that goes up on every label, such as <code>{"{{serial:0001}}"}</code>, and dates worked out when
        you print, such as a best-before date ninety days from today: <code>{"{{date+90d}}"}</code>. The <b>Label #</b> button inserts the
        record&apos;s number.
      </p>

      <h2>5. Choose what prints</h2>
      <p>
        You rarely want the whole sheet. In the print panel, print the current record, all of them, a range such as 20 to 45, or only the rows
        you ticked in the Data tab. At a packing table, print one label, move to the next record and print again.
      </p>

      <h2>6. Print</h2>
      <p>
        Choose the printer and press Print. Each record comes out as its own label, sized to your stock. The printer can be on this PC, or on
        another device on your account, such as the PC in the warehouse.{" "}
        <Link href="/print-anywhere">How printing through another device works</Link>.
      </p>

      <h2>On the phone</h2>
      <p>
        The Android app prints from spreadsheets too. Search inside the data to find a product, or scan its barcode with the camera to jump
        straight to its row, then print it over Bluetooth, USB or the network.
      </p>

      <h2>When the list lives somewhere else</h2>
      <p>
        If your products are in SQL Server, MySQL, PostgreSQL or SQLite, skip the export and{" "}
        <Link href="/database-label-printing">print labels straight from the database</Link>. If the team keeps the list in a Google Sheet that
        changes every day, the Business plan keeps a live copy for everyone. More on{" "}
        <Link href="/print-labels-from-excel">printing labels from Excel and CSV</Link>.
      </p>
    </Article>
  );
}
