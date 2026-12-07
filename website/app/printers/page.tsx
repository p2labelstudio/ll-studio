import type { Metadata } from "next";
import Link from "next/link";
import PageHead from "@/components/PageHead";
import CtaBand from "@/components/CtaBand";

export const metadata: Metadata = {
  title: "Supported label printers: thermal, TSPL, ZPL, ESC/POS",
  description:
    "What LL Studio prints to today: any printer with a Windows driver, plus Dothantech, TSPL, ZPL and ESC/POS printers directly. What is tested, and what is next.",
};

type Row = { what: string; brands: string; how: string; status: "ok" | "test" | "soon"; label: string };

const rows: Row[] = [
  {
    what: "Any printer with a Windows driver",
    brands: "Zebra, TSC, Honeywell, SATO, Brother and every other brand that installs as a Windows printer",
    how: "Normal Windows print queue. The label is sent as an image at the printer’s own resolution.",
    status: "ok",
    label: "Works on PC",
  },
  {
    what: "Dothantech and WePrint",
    brands: "DP and LD series, Detonger",
    how: "Direct over Bluetooth, on PC and phone.",
    status: "ok",
    label: "Works",
  },
  {
    what: "TSPL",
    brands: "TSC, 4BARCODE, Xprinter, Gprinter, Munbyn, Rollo",
    how: "The printer’s own language, over USB, network or Bluetooth.",
    status: "ok",
    label: "Works",
  },
  {
    what: "ESC/POS raster",
    brands: "Receipt and small label printers",
    how: "Raster image over USB, network or Bluetooth.",
    status: "ok",
    label: "Works",
  },
  {
    what: "ZPL",
    brands: "Zebra",
    how: "Built in. We are still checking it on real Zebra hardware.",
    status: "test",
    label: "Being verified",
  },
  {
    what: "Niimbot, Phomemo, Cat printers",
    brands: "Mini and label models",
    how: "Experimental support.",
    status: "test",
    label: "Experimental",
  },
  {
    what: "EPL2, CPCL, SBPL, Honeywell DPL",
    brands: "Older Zebra and Eltron, Zebra and Honeywell mobile, SATO, Honeywell, Intermec and Datamax",
    how: "Direct language support, mainly for use from the phone or with no Windows driver.",
    status: "soon",
    label: "Planned",
  },
  {
    what: "Brother raster",
    brands: "QL and PT series",
    how: "Direct over Bluetooth and USB, including from the phone.",
    status: "soon",
    label: "Planned",
  },
];

export default function Printers() {
  return (
    <>
      <PageHead
        title="Works with your printers."
        lead="If it installs as a Windows printer, LL Studio can print to it. Many cheap Bluetooth printers work directly, from the phone too."
        color="var(--field-4)"
      />

      <section className="band" aria-labelledby="pt-table">
        <h2 id="pt-table" className="h2" data-rv>
          What works today
        </h2>
        <div className="tablewrap" data-rv>
          <table className="compare">
            <thead>
              <tr>
                <th scope="col">Printer or language</th>
                <th scope="col">Brands</th>
                <th scope="col">How it prints</th>
                <th scope="col">Status</th>
              </tr>
            </thead>
            <tbody>
              {rows.map((r) => (
                <tr key={r.what}>
                  <th scope="row" style={{ color: "#fff", fontWeight: 500 }}>
                    {r.what}
                  </th>
                  <td>{r.brands}</td>
                  <td>{r.how}</td>
                  <td>
                    <span className={`status ${r.status}`}>{r.label}</span>
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      </section>

      <section className="band on-field" style={{ background: "var(--field-2)" }} aria-labelledby="pt-conn">
        <h2 id="pt-conn" className="h2" data-rv>
          How it connects
        </h2>
        <div className="cols">
          <div className="col-a" data-rv>
            <p className="lead">On Windows</p>
            <ul className="dotlist" style={{ marginTop: 18 }}>
              <li>Windows print queue</li>
              <li>Network, port 9100</li>
              <li>Serial and direct USB</li>
              <li>Bluetooth LE</li>
              <li>IPP and AirPrint</li>
            </ul>
          </div>
          <div className="col-b" data-rv>
            <p className="lead">On Android</p>
            <ul className="dotlist" style={{ marginTop: 18 }}>
              <li>Bluetooth LE and Bluetooth Classic</li>
              <li>Wi-Fi and network, port 9100</li>
              <li>IPP and AirPrint</li>
              <li>USB</li>
            </ul>
          </div>
        </div>
        <p className="body" style={{ marginTop: 40 }} data-rv>
          Resolution is 203, 300 or 600 dpi, or whatever the driver reports, with offset, scale and upside-down settings per printer.
          Large labels such as 4×6 inch shipping labels are supported; we are still checking the largest sizes at 600 dpi.
        </p>
      </section>

      <section className="band" aria-labelledby="pt-ind">
        <h2 id="pt-ind" className="h2" data-rv>
          Industrial printers
        </h2>
        <div className="cols">
          <div className="col-a lead" data-rv>
            Today they print through their Windows driver. Direct support is the next milestone.
          </div>
          <div className="col-b body" data-rv>
            <p>
              A Zebra, TSC, Honeywell, SATO or Brother printer with a Windows driver prints from LL Studio on PC right now, and you can send
              jobs to it from your phone through the PC. What is not there yet is talking to those printers in their own languages from the
              phone, reading status and errors back from them, RFID encoding, and cutter or peeler options.
            </p>
            <p>
              If you run industrial printers and need one of those,{" "}
              <Link href="/contact?topic=printers" className="link">
                tell us which printer
              </Link>
              . It decides what we build first.
            </p>
          </div>
        </div>
      </section>

      <CtaBand />
    </>
  );
}
