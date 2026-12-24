import Link from "next/link";
import Article, { articleMetadata } from "@/components/Article";
import Shot from "@/components/Shot";
import YouTubeVideo from "@/components/YouTubeVideo";
import { post } from "@/lib/posts";
import { JsonLd, SITE } from "@/lib/seo";
import { DESIGNER_VIDEO } from "@/lib/site";

const slug = "how-to-design-a-label";
export const metadata = articleMetadata(slug);

const VIDEO_TITLE = "How to design a label: every tool in LL Studio, on PC and Android";
const POSTER = "/media/ll-studio-designer.jpg";

/** A link to the moment in the video where a step is shown. */
function At({ time }: { time: string }) {
  const [m, s] = time.split(":").map(Number);
  return <a href={`${DESIGNER_VIDEO.youtube}&t=${m * 60 + s}s`}>Watch this step on YouTube ({time})</a>;
}

export default function Post() {
  return (
    <Article slug={slug}>
      <JsonLd
        data={{
          "@context": "https://schema.org",
          "@type": "VideoObject",
          name: VIDEO_TITLE,
          description: post(slug).description,
          thumbnailUrl: `${SITE}${POSTER}`,
          uploadDate: "2026-12-24T00:00:00Z",
          duration: "PT6M20S",
          embedUrl: `https://www.youtube.com/embed/${DESIGNER_VIDEO.id}`,
          url: DESIGNER_VIDEO.youtube,
        }}
      />
      <p>
        This guide builds one label from nothing: a jar of mango pickle with a name, a photo, a nutrition table, a barcode and a border. It
        uses almost every tool in the LL Studio designer, so by the end you can make your own. The video shows the same steps in six minutes.
        It has music but no speech, so you can watch it with the sound off.
      </p>
      <YouTubeVideo id={DESIGNER_VIDEO.id} name="designer" title={VIDEO_TITLE} poster={POSTER} />

      <h2>1. Start with the size</h2>
      <p>
        Measure one label on your roll, width first. In LL Studio, open <b>New &amp; open</b> and pick a common size, or type your own under{" "}
        <b>Custom size</b> and choose <b>Create</b>. The pickle label is 60 × 40 mm.
      </p>
      <p>
        With nothing selected, the <b>Properties</b> tab on the right shows the label itself: its name, size, rounded corners (only for the preview) and the gap
        between labels on the roll. Get these right first, because everything you place depends on them. <At time="0:06" />.
      </p>

      <h2>2. Add the text</h2>
      <p>
        Press <kbd>T</kbd> and start typing. Font, size, bold, italic, alignment and character width are on the right. Drag the text where you
        want it, and pink guides show when it lines up with the label or another object.
      </p>
      <ul>
        <li>
          If the text outgrows its box, choose <b>Fit box to text</b>.
        </li>
        <li>
          If the text will change from label to label, tick <b>Shrink long lines to fit</b> instead, so a long product name does not run off
          the edge.
        </li>
        <li>Make the product name clearly the biggest thing on the label. Two sizes of text are usually enough for the rest.</li>
      </ul>
      <p>
        <At time="0:21" />.
      </p>

      <h2>3. Add a barcode or QR code</h2>
      <p>
        Press <kbd>B</kbd> for a barcode, type its number, and pick the type. Products sold in shops normally use <b>EAN-13</b> or{" "}
        <b>UPC-A</b>. For your own stock codes, <b>Code 128</b> takes letters and numbers.
      </p>
      <p>
        Scanners need clear space on both sides of the bars. LL Studio warns you when a barcode is too close to the edge. Move it, or choose a
        smaller bar width, such as <b>0.25 mm</b>.
      </p>
      <p>
        Press <kbd>Q</kbd> for a QR code, then say what it should do when scanned: open a web page, join a Wi-Fi network, save a contact, start
        an email and more. LL Studio writes the code for you. <At time="0:50" />.
      </p>

      <h2>4. Add a picture, a table and a border</h2>
      <p>
        A thermal printer prints black or nothing, with no greys. When you add a picture, choose how it is converted: <b>Black &amp; white</b>{" "}
        for logos and line art, <b>Dither</b> for photos. Adjust the level and brightness until it looks clear on screen.
      </p>
      <p>You can also add:</p>
      <ul>
        <li>
          <b>Table:</b> good for nutrition facts or specifications. Type the cells, and use Tab to move to the next column.
        </li>
        <li>
          <b>Lines and shapes:</b> press <kbd>L</kbd> for a line and <kbd>R</kbd> for a shape.
        </li>
        <li>
          <b>Date:</b> press <kbd>D</kbd>. It prints the current date, in the format you choose.
        </li>
        <li>
          <b>Arc text:</b> bends words around a round label or logo.
        </li>
        <li>
          <b>Borders:</b> 33 of them, from a thin line to hazard stripes.
        </li>
      </ul>
      <p>
        <At time="1:31" />.
      </p>

      <h2>5. Line everything up</h2>
      <p>
        Drag a box around several objects to select them, then align them or space them out evenly. These keys save the most time:
      </p>
      <ul>
        <li>
          <kbd>Ctrl</kbd>+<kbd>G</kbd> groups objects, so they move as one.
        </li>
        <li>
          <kbd>Ctrl</kbd>+<kbd>R</kbd> rotates by 90 degrees.
        </li>
        <li>
          The arrow keys nudge by 0.1 mm, or a full millimetre with <kbd>Shift</kbd>.
        </li>
        <li>
          <kbd>Ctrl</kbd>+<kbd>Z</kbd> undoes, one step at a time.
        </li>
        <li>
          <kbd>Ctrl</kbd>+<kbd>0</kbd> fits the label to the window again after zooming.
        </li>
      </ul>
      <p>
        <b>Layers</b> lists everything on the label. Lock the border there, or send it to the back, and it stops getting in the way when you
        click something inside it. <At time="2:36" />.
      </p>
      <Shot name="pc-designer" alt="The LL Studio designer on Windows, with a jam label open and its barcode selected" />
      <p className="post-note">Another example, a jam label: Layers on the left, Properties on the right.</p>

      <h2>6. Turn one design into many labels</h2>
      <p>
        Drop an Excel or CSV file on the window, and every row becomes a label. Select a text box, barcode or QR code, then click the
        column that should fill it, next to <b>Insert</b> on the right. Step through the rows before you print, and look for the longest name and the longest code.
      </p>
      <p>
        You can also add a serial number that counts up on each label, and a date worked out for you: the{" "}
        <b>Expiry +30d</b> button prints the date 30 days from today. If your roll has labels side by side, set how many there are under <b>Multi-up</b>, design the first one, and choose{" "}
        <b>Copy first section to all</b>. <At time="3:22" />.
      </p>
      <p>
        The full steps are in <Link href="/blog/how-to-print-labels-from-excel">How to print labels from Excel</Link>.
      </p>

      <h2>7. Save it, or start from a template</h2>
      <p>
        Press <kbd>Ctrl</kbd>+<kbd>S</kbd> and a new label is kept in your own templates, ready for next time. The Free plan keeps three; paid
        plans have no limit. If you would rather not start from a blank page, the Solo plan and up include ready-made designs, sorted by trade.
        Open one and change what you need. <At time="4:10" />.
      </p>

      <h2>On your phone</h2>
      <p>
        The Android app has a label designer too. Tap a tool to add it, then drag it into place. It also does some things a PC does not:
      </p>
      <ul>
        <li>
          <b>Signature:</b> sign with your finger.
        </li>
        <li>
          <b>Scan:</b> point the camera at a barcode or QR code to copy it onto the label.
        </li>
        <li>
          <b>Scan text:</b> take a photo of printed words and use them as text.
        </li>
        <li>
          <b>Voice:</b> say the text instead of typing it.
        </li>
      </ul>
      <p>
        <At time="4:41" />.
      </p>

      <h2>Before you print the whole roll</h2>
      <p>
        Print one label. Read it at arm&apos;s length, and scan the barcode with a phone or your own scanner. If the print sits to one side or
        looks pale, see <Link href="/blog/barcode-labels-on-tsc-xprinter-thermal-printer">how to line up a thermal printer</Link>.
      </p>
      <p>
        The designer is in the Free plan, on Windows, Linux and Android. <Link href="/download">Download LL Studio</Link> and make your first
        label.
      </p>
    </Article>
  );
}
