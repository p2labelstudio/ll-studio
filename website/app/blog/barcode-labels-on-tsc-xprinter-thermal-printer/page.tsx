import Link from "next/link";
import Article, { articleMetadata } from "@/components/Article";

const slug = "barcode-labels-on-tsc-xprinter-thermal-printer";
export const metadata = articleMetadata(slug);

export default function Post() {
  return (
    <Article slug={slug}>
      <p>
        TSC, Xprinter, 4BARCODE and many other thermal label printers speak the same command language, <b>TSPL</b>. LL Studio can talk TSPL to
        them directly, which gives sharper barcodes and faster printing than going through a generic driver. Here is how to set one up and get
        the first barcode label to line up.
      </p>

      <h2>1. Connect the printer</h2>
      <p>You have two ways in, and you can switch later:</p>
      <ul>
        <li>
          <b>Through its Windows driver.</b> If the printer is already installed in Windows, it appears in LL Studio&apos;s printer list.
        </li>
        <li>
          <b>Without a driver.</b> Choose <b>Add a printer</b> and pick how it is connected: <b>USB</b>, <b>Network</b> (label printers on raw
          port 9100), or <b>Serial / COM</b>, which includes Bluetooth printers you have already paired.
        </li>
      </ul>

      <h2>2. Tell LL Studio it speaks TSPL</h2>
      <p>
        In the print panel, open <b>Printer setup</b> and set <b>Language</b> to <b>TSPL (TSC, Xprinter, 4BARCODE…)</b>. Set{" "}
        <b>Resolution</b> to your printer&apos;s: most desktop label printers are <b>203 dpi</b>, sharper ones <b>300 dpi</b>. It is printed on
        the printer&apos;s label or in its manual.
      </p>
      <p>
        With TSPL, darkness and speed go to the printer with each job. Through the Windows driver, LL Studio applies darkness as image tone and
        the speed is set in the driver instead.
      </p>

      <h2>3. Match the label to your roll</h2>
      <p>
        Measure one label: width and height in millimetres, and the <b>gap</b> between labels (usually 2 or 3 mm). Set the label size to match,
        or start from a ready-made template of that stock size, and set the gap in Printer setup. A wrong gap is the most common reason labels
        creep up or down the roll.
      </p>

      <h2>4. Add the barcode</h2>
      <p>
        Add a barcode object and choose its type. For products on a shop shelf, <b>EAN-13</b> or <b>UPC-A</b>; for your own stock codes,{" "}
        <b>Code 128</b>, which takes letters and numbers; for cartons, <b>ITF-14</b>. Turn on the human-readable text if people need to read the
        number as well.
      </p>
      <p>Two rules keep barcodes scanning:</p>
      <ul>
        <li>
          <b>Leave quiet space</b> on both sides of the bars, at least ten times the narrowest bar. Do not run it to the edge of the label.
        </li>
        <li>
          <b>Do not squash it.</b> Make the barcode wider rather than shorter. At 203 dpi, very small barcodes lose detail, so give them room.
        </li>
      </ul>

      <h2>5. Line up the first label</h2>
      <p>
        Choose <b>Print alignment sheet</b>. It prints a numbered millimetre ruler, so you can see how far off the print is. If everything is a
        little to one side or a little wide, enter that under <b>Printer correction</b>: offsets and scale saved for this printer only, used on
        every label after.
      </p>
      <p>
        If the print is too pale or smudged, adjust <b>Darkness</b> a step at a time. Too dark makes the bars bleed together, which is as bad
        for scanning as too light.
      </p>

      <h2>6. Print one, then many</h2>
      <p>
        Print a single label and scan it with a phone or the scanner at your till. When it reads, print the rest: a run of serial numbers with{" "}
        <code>{"{{serial:0001}}"}</code>, or a label for every row of your product list.{" "}
        <Link href="/blog/how-to-print-labels-from-excel">How to print labels from Excel</Link>.
      </p>

      <h2>Other printers</h2>
      <p>
        Zebra printers use <b>ZPL</b> and receipt-style printers use <b>ESC/POS</b>; the steps are the same with the other language chosen. See
        the <Link href="/printers">full printer list</Link>, and more about{" "}
        <Link href="/barcode-label-software">barcode labels in LL Studio</Link>.
      </p>
    </Article>
  );
}
