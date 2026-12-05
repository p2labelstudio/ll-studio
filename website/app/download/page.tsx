import type { Metadata } from "next";
import Link from "next/link";
import PageHead from "@/components/PageHead";

export const metadata: Metadata = {
  title: "Download",
  description: "Download LL Studio for Windows 10/11 and Android 8.0+. macOS, Linux and iOS are coming soon. Every new account gets 14 days of the Business plan, no card needed.",
};

const windowsUrl = process.env.NEXT_PUBLIC_WINDOWS_URL;
const androidUrl = process.env.NEXT_PUBLIC_ANDROID_URL;

export default function Download() {
  return (
    <>
      <PageHead
        title="Download LL Studio."
        lead="Create an account in the app and you get 14 days of the Business plan. No card. After that you pick a plan or fall back to Free."
        color="var(--field-5)"
      />

      <section className="band" aria-labelledby="dl-h">
        <h2 id="dl-h" className="sr-only">
          Downloads
        </h2>
        <div className="dl-grid">
          <div className="dl" style={{ background: "var(--field-1)" }} data-rv>
            <h2>Windows</h2>
            <p>The full designer, data printing and print-from-anywhere, for your desk. Windows 10 and 11, 64-bit. Runs quietly in the background so the PC keeps printing for your other devices.</p>
            <a className="btn" href={windowsUrl ?? "/contact?topic=early"}>
              {windowsUrl ? "Download for Windows" : "Get the Windows installer"}
            </a>
          </div>
          <div className="dl" data-rv style={{ ["--d" as string]: "90ms", background: "var(--field-3)" }}>
            <h2>Android</h2>
            <p>Print from the phone, share its Bluetooth printer with your other devices. Android 8.0+.</p>
            <a className="btn" href={androidUrl ?? "/contact?topic=early"}>
              {androidUrl ? "Download for Android" : "Get the Android app"}
            </a>
          </div>
        </div>
        <ul className="soon" aria-label="Coming soon">
          {["macOS", "Linux", "iOS"].map((x) => (
            <li key={x}>
              <b>{x}</b>
              <span className="status soon">Coming soon</span>
            </li>
          ))}
        </ul>
        {!windowsUrl && !androidUrl && (
          <p className="muted body" style={{ marginTop: 24 }}>
            Download links go live when subscriptions open. Until then these buttons ask for early access.
          </p>
        )}
      </section>

      <section className="band" style={{ background: "var(--surface)" }} aria-labelledby="dl-req">
        <h2 id="dl-req" className="h2" data-rv>
          Good to know
        </h2>
        <ul className="row-list" style={{ marginTop: 40 }}>
          <li data-rv>
            <h3>macOS, Linux and iOS are coming soon</h3>
            <p>LL Studio runs on Windows 10/11 and Android 8.0+ today. If you need another platform, tell us which.</p>
          </li>
          <li data-rv>
            <h3>Your printer</h3>
            <p>
              Check the{" "}
              <Link href="/printers" className="link">
                supported printers
              </Link>{" "}
              before you buy hardware.
            </p>
          </li>
          <li data-rv>
            <h3>Moving from BarTender or WePrint</h3>
            <p>LL Studio opens BarTender (.btw) and WePrint or Weida (.wdfx) files.</p>
          </li>
        </ul>
      </section>
    </>
  );
}
