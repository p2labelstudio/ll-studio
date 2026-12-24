import Link from "next/link";
import Article, { articleMetadata } from "@/components/Article";

const slug = "bartender-alternative-open-btw-files";
export const metadata = articleMetadata(slug);

export default function Post() {
  return (
    <Article slug={slug}>
      <p>
        Many shops and warehouses have years of labels saved as BarTender <code>.btw</code> files. Changing label software usually means
        redrawing every one of them. LL Studio opens <code>.btw</code> files itself, without BarTender installed, so you can keep the labels
        you have and print them from Windows, Linux and Android.
      </p>

      <h2>What comes across</h2>
      <p>LL Studio reads BarTender documents from the BarTender 2016 format family onwards, including files saved by BarTender 2022. It brings over:</p>
      <ul>
        <li>The label size, and each object&apos;s position and rotation.</li>
        <li>Text, with its font and size.</li>
        <li>Barcodes and QR codes.</li>
        <li>Boxes, rounded boxes, ellipses and other shapes.</li>
        <li>Pictures and tables.</li>
      </ul>
      <p>
        If an object cannot be read, the document still opens, and LL Studio lists the objects it left out by name, so you know exactly what to
        add back.
      </p>

      <h2>How to bring your labels over</h2>
      <ol>
        <li>
          <b>One label:</b> open it from the start screen with <b>Open a file…</b>, or drop the <code>.btw</code> file on the window. It is
          added to your templates.
        </li>
        <li>
          <b>A whole folder:</b> in the Templates tab, choose <b>Import files…</b> and select them all. They go into your library without
          opening each one.
        </li>
        <li>
          <b>Check, then print one.</b> Look over each label against a printed original, especially fonts: if a font is not on this computer,
          another is used. Then print a single label before a full run.
        </li>
      </ol>

      <h2>Saving back to .btw</h2>
      <p>
        If some sites still run BarTender while others move over, you do not have to fork your labels. LL Studio can save a design to a new{" "}
        <code>.btw</code> file as well as its own format, so changes can travel both ways while you switch.
      </p>

      <h2>What you get on the other side</h2>
      <ul>
        <li>
          <b>The same label on every device.</b> Templates sync to your PC and phones, and any device can print to any printer on your account.{" "}
          <Link href="/print-anywhere">How print from anywhere works</Link>.
        </li>
        <li>
          <b>Data printing built in.</b> Labels from Excel, CSV or a database, with serial numbers and dates.{" "}
          <Link href="/database-label-printing">Labels from a database</Link>.
        </li>
        <li>
          <b>Thermal printers directly.</b> TSPL, ZPL and ESC/POS printers without a driver, plus any printer with a Windows driver.{" "}
          <Link href="/printers">Supported printers</Link>.
        </li>
        <li>
          <b>Unlimited printers on every plan.</b> People who only press Print are free on Team and above, and there is a free plan to try it
          on two computers or phones. <Link href="/pricing">See plans</Link>.
        </li>
      </ul>

      <h2>Try it with your own files</h2>
      <p>
        The quickest test is your hardest label. <Link href="/download">Download LL Studio</Link>, open a few of your <code>.btw</code> files
        and print them. Every new account gets 14 days of the Business plan, no card needed. If one does not come across well,{" "}
        <Link href="/contact">tell us</Link> and send the file if you can: that is how the import keeps getting better.
      </p>
      <p className="post-note">
        BarTender is a trademark of Seagull Scientific. LL Studio is not affiliated with or endorsed by Seagull Scientific.
      </p>
    </Article>
  );
}
