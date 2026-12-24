import type { Metadata } from "next";
import Link from "next/link";
import Code from "@/components/Code";

export const metadata: Metadata = {
  title: "Print from other software",
  description: "Print labels from an ERP, a web shop or your own program with LL Studio: a file dropped in a folder, the Print API, or webhooks.",
};

export default function Automation() {
  return (
    <>
      <h1>Print from other software</h1>
      <p className="docs-lead">
        Your ERP, web shop or own program can print labels in two ways: save a file in a folder, or send a web request. Both come with the
        Business and Enterprise <Link href="/pricing">plans</Link> of LL Studio Cloud. In the app they are in your account window, under
        Automation.
      </p>

      <h2 id="file-drop">Drop a file in a folder</h2>
      <p>
        The simplest way, and the one most business software can already do: it exports a CSV or Excel file to a folder, and the PC with the
        printer prints one label for each row.
      </p>
      <ol>
        <li>On the Windows or Linux computer that has the printer, open Automation and choose <b>Watch a folder</b>.</li>
        <li>Pick an empty folder, the label and the printer. A shared network folder works too.</li>
        <li>Let your software save its files there. LL Studio has to be open; it may be in the tray.</li>
      </ol>
      <p>The first row of the file holds the column names, spelled as the label uses them:</p>
      <Code label="orders.csv">{`SKU,Name,Price,Qty
SF-1001,Orange jam,1.20,3
SF-1002,Mango pickle,1.80,1`}</Code>
      <ul>
        <li>CSV, TXT, XLSX, XLSM, XLS and ODS files print, up to 10,000 rows each.</li>
        <li>To print a different number for each row, choose the quantity column under Data in the label first.</li>
        <li>
          A printed file moves to the folder <code>Printed</code>. One that could not print moves to <code>Failed</code>, with a text file
          that says why. Nothing is tried twice, so no label comes out twice by itself.
        </li>
        <li>Save the file under another name, such as <code>orders.tmp</code>, and rename it when it is complete, if your software is slow to write it.</li>
      </ul>

      <h2 id="print-api">The Print API</h2>
      <p>
        A web request that prints a label from your shared library on a printer of any computer or phone in your team, wherever that is. Make a
        key under Automation; it is shown once.
      </p>
      <Code label="Print two labels">{`curl https://api.p2label.com/v1/print \\
  -H "Authorization: Bearer lls_your_key" \\
  -H "Content-Type: application/json" \\
  -d '{
    "template": "Shelf tag",
    "printer": "Zebra ZD421",
    "records": [
      { "SKU": "SF-1001", "Name": "Orange jam" },
      { "SKU": "SF-1002", "Name": "Mango pickle" }
    ],
    "copies": 1
  }'`}</Code>
      <p>
        The answer holds a <code>job</code> id. If the computer with the printer is off, the print waits for it up to 30 minutes.
      </p>
      <ul>
        <li><code>GET /v1/printers</code>: your computers and phones, and the printers on them.</li>
        <li><code>GET /v1/templates</code>: the labels in your shared library.</li>
        <li><code>POST /v1/print</code>: prints. Send <code>records</code>, or <code>headers</code> and <code>rows</code>, or neither for a label without data.</li>
        <li><code>GET /v1/jobs/&lt;job&gt;</code>: whether it printed.</li>
      </ul>

      <h2 id="webhooks">Webhooks</h2>
      <p>
        LL Studio can call your program when a job is done or has failed, and at every print. Add the address under Automation. Each call is
        signed: the header <code>X-LLStudio-Signature</code> holds <code>t=</code> the time and <code>v1=</code> the HMAC-SHA256 of the time,
        a dot and the body, made with the secret you were shown.
      </p>
    </>
  );
}
