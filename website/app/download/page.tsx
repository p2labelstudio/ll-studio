import type { Metadata } from "next";
import Link from "next/link";
import Code from "@/components/Code";
import PageHead from "@/components/PageHead";
import { REPO, REVIEW, STORES } from "@/lib/site";

export const metadata: Metadata = {
  title: "Download the label printing app for Windows, Linux and Android",
  description: "Download LL Studio for Windows 10/11, Linux and Android 8.0+. macOS and iOS are coming soon. Every new account gets 14 days of the Business plan, no card needed.",
};

const windowsUrl = process.env.NEXT_PUBLIC_WINDOWS_URL;
const androidUrl = process.env.NEXT_PUBLIC_ANDROID_URL;
const linuxUrl = process.env.NEXT_PUBLIC_LINUX_URL;

export default function Download() {
  return (
    <>
      <PageHead
        title="Download LL Studio."
        lead="Create an account in the app and you get 14 days of the Business plan. No card. After that you pick a plan or fall back to Free."
        color="var(--field-5)"
        compact
      >
        <a className="btn" href={windowsUrl ?? "/contact?topic=early"} data-track="file_download" data-track-props='{"platform":"windows","edition":"official","location":"head"}'>
          Download for Windows
        </a>
        <a className="btn btn-ghost" href={androidUrl ?? "/contact?topic=early"} data-track="file_download" data-track-props='{"platform":"android","edition":"official","location":"head"}'>
          Android app (APK)
        </a>
        {linuxUrl && (
          <a className="btn btn-ghost" href={linuxUrl} data-track="file_download" data-track-props='{"platform":"linux","edition":"official","location":"head"}'>
            Linux
          </a>
        )}
      </PageHead>

      <section className="band" aria-labelledby="dl-h">
        <div className="dl-head" data-rv>
          <span className="dl-tag dl-tag-official">Official · signed by us</span>
          <h2 id="dl-h">Official apps</h2>
          <p className="muted">For LL Studio Cloud accounts: sync, teams and printing from any device, with automatic updates.</p>
        </div>
        <div className="dl-grid dl-grid-3">
          <article className="dl" style={{ background: "var(--field-3)" }} data-rv>
            <header className="dl-card-head">
              <h3>Android</h3>
              {!STORES.playLive && <span className="dl-status">Google Play coming soon</span>}
            </header>
            <p>Print from the phone, share its Bluetooth printer with your other devices. Android 8.0+.</p>
            <footer className="dl-actions">
              {STORES.playLive && (
                <a className="play-badge" href={STORES.play} data-track="cta_click" data-track-props='{"label":"google_play","location":"download"}'>
                  <img src="https://play.google.com/intl/en_us/badges/static/images/badges/en_badge_web_generic.png" alt="Get it on Google Play" width="646" height="250" />
                </a>
              )}
              <a
                className={STORES.playLive ? "btn btn-alt" : "btn"}
                href={androidUrl ?? "/contact?topic=early"}
                data-track="file_download"
                data-track-props='{"platform":"android","edition":"official"}'
              >
                {STORES.playLive ? "Or download the APK" : "Download the APK"}
              </a>
            </footer>
          </article>
          <article className="dl" data-rv style={{ ["--d" as string]: "60ms", background: "var(--field-1)" }}>
            <h3>Windows</h3>
            <p>The full designer, data printing and print-from-anywhere, for your desk. Windows 10 and 11, 64-bit; installs without administrator rights. Keeps printing in the background for your other devices.</p>
            {STORES.wingetLive && (
              <div className="dl-cmd">
                <p>Or with winget, in a terminal:</p>
                <Code label="winget command for Windows">{STORES.winget.official}</Code>
              </div>
            )}
            <footer className="dl-actions">
              <a className="btn" href={windowsUrl ?? "/contact?topic=early"} data-track="file_download" data-track-props='{"platform":"windows","edition":"official"}'>
                {windowsUrl ? "Download for Windows" : "Get the Windows installer"}
              </a>
            </footer>
          </article>
          {linuxUrl && (
            <article className="dl" data-rv style={{ ["--d" as string]: "120ms", background: "var(--field-4)" }}>
              <h3>Linux</h3>
              <p>The same desktop app for 64-bit Linux: Ubuntu 24.04, Debian 12, Fedora 38 or newer. Unpack it and run ll-studio.</p>
              {STORES.snapLive && (
                <div className="dl-cmd">
                  <p>
                    Or from the <a href="https://snapcraft.io/ll-studio">Snap Store</a>, in a terminal:
                  </p>
                  <Code label="Snap command for Linux">{STORES.snap.official}</Code>
                </div>
              )}
              <footer className="dl-actions">
                <a className="btn" href={linuxUrl} data-track="file_download" data-track-props='{"platform":"linux","edition":"official"}'>
                  Download for Linux
                </a>
              </footer>
            </article>
          )}
        </div>
        <div className="dl-soon" data-rv>
          <ul aria-label="Coming soon">
            {["macOS", "iOS"].map((x) => (
              <li key={x}>
                <b>{x}</b>
                <span className="status soon">Coming soon</span>
              </li>
            ))}
          </ul>
          <p className="muted">
            Need another platform? <Link href="/contact" className="link">Tell us which</Link>.
          </p>
        </div>
        {!windowsUrl && !androidUrl && (
          <p className="muted body" style={{ marginTop: 24 }}>
            Download links go live when subscriptions open. Until then these buttons ask for early access.
          </p>
        )}
      </section>

      <section className="band oss" aria-labelledby="oss-h">
        <div className="dl-head" data-rv>
          <span className="dl-tag dl-tag-open">Open source · AGPL-3.0</span>
          <h2 id="oss-h">Community edition</h2>
          <p className="muted">
            Free and open source. The same designer and printing; for sync and teams, sign in to{" "}
            <Link href="/self-host" className="link">your own server</Link> or to LL Studio Cloud (a 14-day trial, then the free plan).
          </p>
          <p className="dl-warn">Paid plan features (live data, schedules, the print API, single sign-on) are in the official apps above.</p>
        </div>
        <ul className="oss-list">
          <li data-rv>
            <span className="oss-plat">Windows · Linux · Android</span>
            <h3 className="oss-name">
              <svg aria-hidden="true" viewBox="0 0 24 24" width="24" height="24" fill="currentColor">
                <path d="M12 .3a12 12 0 0 0-3.8 23.4c.6.1.8-.3.8-.6v-2c-3.3.7-4-1.6-4-1.6-.6-1.4-1.4-1.8-1.4-1.8-1-.7.1-.7.1-.7 1.2 0 1.9 1.2 1.9 1.2 1 1.8 2.8 1.3 3.5 1 0-.8.4-1.3.7-1.6-2.7-.3-5.5-1.3-5.5-5.9 0-1.3.5-2.4 1.2-3.2 0-.3-.5-1.5.2-3.2 0 0 1-.3 3.3 1.2a11.5 11.5 0 0 1 6 0C17.3 4.7 18.3 5 18.3 5c.7 1.7.2 2.9.1 3.2.8.8 1.2 1.9 1.2 3.2 0 4.6-2.8 5.6-5.5 5.9.5.4.9 1.1.9 2.2v3.3c0 .3.1.7.8.6A12 12 0 0 0 12 .3" />
              </svg>
              GitHub releases
            </h3>
            <p>Windows, Linux and Android, built from the source by GitHub Actions.</p>
            <a className="btn" href={`${REPO}/releases/latest`} data-track="cta_click" data-track-props='{"label":"community_github","location":"download"}'>
              Get it on GitHub
            </a>
          </li>
          <li data-rv style={{ ["--d" as string]: "60ms" }}>
            <span className="oss-plat">Android</span>
            <h3 className="oss-name">
              <img src="/stores/obtainium.png" alt="" width="24" height="24" />
              Obtainium
            </h3>
            <p>Android: installs and updates the app straight from our GitHub releases.</p>
            <a className="btn" href={STORES.obtainium} data-track="cta_click" data-track-props='{"label":"obtainium","location":"download"}'>
              Add to Obtainium
            </a>
          </li>
          {STORES.orionLive && (
            <li data-rv style={{ ["--d" as string]: "120ms" }}>
              <span className="oss-plat">Android</span>
              <h3 className="oss-name">
                <img src="/stores/orion.svg" alt="" width="24" height="24" />
                Orion Store
              </h3>
              <p>Android: the community app in the Orion Store catalogue.</p>
              <a className="btn" href={STORES.orion} data-track="cta_click" data-track-props='{"label":"orion","location":"download"}'>
                Get it on Orion Store
              </a>
            </li>
          )}
          {(STORES.wingetLive || STORES.snapLive) && (
            <li data-rv>
              <span className="oss-plat">{[STORES.wingetLive && "Windows", STORES.snapLive && "Linux"].filter(Boolean).join(" · ")}</span>
              <h3 className="oss-name">In a terminal</h3>
              {STORES.wingetLive && (
                <div className="oss-cmd">
                  <p>Windows, with winget:</p>
                  <Code label="winget command for the community edition">{STORES.winget.community}</Code>
                </div>
              )}
              {STORES.snapLive && (
                <div className="oss-cmd">
                  <p>
                    Linux, from the{" "}
                    <a href="https://snapcraft.io/ll-studio-community" className="link">
                      Snap Store
                    </a>
                    :
                  </p>
                  <Code label="Snap command for the community edition">{STORES.snap.community}</Code>
                </div>
              )}
            </li>
          )}
        </ul>
      </section>

      <section className="band" style={{ background: "var(--surface)" }} aria-labelledby="dl-req">
        <h2 id="dl-req" className="h2" data-rv>
          Good to know
        </h2>
        <ul className="row-list" style={{ marginTop: 40 }}>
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
