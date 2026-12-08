import type { Metadata } from "next";
import Link from "next/link";
import PageHead from "@/components/PageHead";
import { REPO, REVIEW } from "@/lib/site";

export const metadata: Metadata = {
  title: "Download the label printing app for Windows, Linux and Android",
  description: "Download LL Studio for Windows 10/11, Linux and Android 8.0+. macOS and iOS are coming soon. Every new account gets 14 days of the Business plan, no card needed.",
};

const windowsUrl = process.env.NEXT_PUBLIC_WINDOWS_URL;
const androidUrl = process.env.NEXT_PUBLIC_ANDROID_URL;
const linuxUrl = process.env.NEXT_PUBLIC_LINUX_URL;
/** The Google Play listing, once the app is published there. */
const playUrl = process.env.NEXT_PUBLIC_PLAY_URL;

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
        <div className="dl-grid dl-grid-3">
          <div className="dl" style={{ background: "var(--field-1)" }} data-rv>
            <span className="dl-tag">Official app</span>
            <h2>Windows</h2>
            <p>The full designer, data printing and print-from-anywhere, for your desk. Windows 10 and 11, 64-bit. Runs quietly in the background so the PC keeps printing for your other devices.</p>
            <a className="btn" href={windowsUrl ?? "/contact?topic=early"} data-track="file_download" data-track-props='{"platform":"windows","edition":"official"}'>
              {windowsUrl ? "Download for Windows" : "Get the Windows installer"}
            </a>
          </div>
          {linuxUrl && (
            <div className="dl" data-rv style={{ ["--d" as string]: "60ms", background: "var(--field-5)" }}>
              <span className="dl-tag">Official app</span>
            <h2>Linux</h2>
              <p>The same desktop app for 64-bit Linux: Ubuntu 24.04, Debian 12, Fedora 38 or newer. Unpack it and run ll-studio.</p>
              <a className="btn" href={linuxUrl} data-track="file_download" data-track-props='{"platform":"linux","edition":"official"}'>
                Download for Linux
              </a>
            </div>
          )}
          <div className="dl" data-rv style={{ ["--d" as string]: "120ms", background: "var(--field-3)" }}>
            <span className="dl-tag">Official app</span>
            <h2>Android</h2>
            <p>Print from the phone, share its Bluetooth printer with your other devices. Android 8.0+.</p>
            <div className="dl-actions">
              {playUrl && (
                <a className="btn" href={playUrl} data-track="cta_click" data-track-props='{"label":"google_play","location":"download"}'>
                  Get it on Google Play
                </a>
              )}
              <a
                className={playUrl ? "btn btn-alt" : "btn"}
                href={androidUrl ?? "/contact?topic=early"}
                data-track="file_download"
                data-track-props='{"platform":"android","edition":"official"}'
              >
                {androidUrl ? (playUrl ? "Download the APK" : "Download for Android") : "Get the Android app"}
              </a>
            </div>
          </div>
          <div className="dl dl-wide" data-rv style={{ ["--d" as string]: "180ms", background: "var(--field-2)" }}>
            <h2>Community edition</h2>
            <p>
              Free and open source, for people who run their own server. The same designer and printing for Windows, Linux and Android, with no
              account with us. Cloud features need your own server; <Link href="/self-host" className="link">here&rsquo;s how</Link>.
            </p>
            <a className="btn" href={`${REPO}/releases/latest`} data-track="cta_click" data-track-props='{"label":"community_github","location":"download_card"}'>
              Get it on GitHub
            </a>
          </div>
        </div>
        <ul className="soon" aria-label="Coming soon">
          {["macOS", "iOS"].map((x) => (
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
            <h3>macOS and iOS are coming soon</h3>
            <p>LL Studio runs on Windows 10/11, Linux and Android 8.0+ today. Need another platform? Tell us which.</p>
          </li>
          <li data-rv>
            <h3>Prefer your own server?</h3>
            <p>
              The free, open-source community edition is on{" "}
              <a href={`${REPO}/releases/latest`} className="link" data-track="cta_click" data-track-props='{"label":"community_github","location":"download"}'>
                GitHub
              </a>
              . See{" "}
              <Link href="/self-host" className="link">
                running your own server
              </Link>
              .
            </p>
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
          <li data-rv>
            <h3>Using it already?</h3>
            <p>
              A short review on{" "}
              <a href={REVIEW.g2} className="link">
                G2
              </a>{" "}
              or{" "}
              <a href={REVIEW.capterra} className="link">
                Capterra
              </a>{" "}
              helps other shops find LL Studio.
            </p>
          </li>
        </ul>
      </section>
    </>
  );
}
