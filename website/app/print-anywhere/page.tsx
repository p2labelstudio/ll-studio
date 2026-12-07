import type { Metadata } from "next";
import Link from "next/link";
import PageHead from "@/components/PageHead";
import CtaBand from "@/components/CtaBand";
import SendDemo from "@/components/SendDemo";
import Shot from "@/components/Shot";

export const metadata: Metadata = {
  title: "Print labels from anywhere, to any of your printers",
  description:
    "Sign in on any device and print to any printer on your account, wherever it is. How LL Studio syncs labels and sends print jobs between your PC and phones.",
};

export default function PrintAnywhere() {
  return (
    <>
      <PageHead
        title="One account. Every printer."
        lead="Your printers belong to your account, not to the computer they are plugged into. Any device you sign in on can print to any of them."
        color="var(--field-2)"
      >
        <Link href="/download" className="btn">
          Start 14 days free
        </Link>
      </PageHead>

      <section className="route" aria-labelledby="pa-try">
        <div className="route-copy">
          <h2 id="pa-try" className="h2" data-rv>
            Try the route.
          </h2>
          <p className="lead" data-rv>
            Pick where it prints and send. The last option is offline, so you can see what happens to a job that cannot be delivered yet.
          </p>
        </div>
        <div className="route-demo" data-rv>
          <SendDemo />
        </div>
      </section>

      <section className="band" aria-labelledby="pa-how">
        <h2 id="pa-how" className="h2" data-rv>
          How it works
        </h2>
        <div className="cols">
          <div className="col-a" data-rv>
            <Shot name="pc-devices" alt="The printer list, showing printers on this PC and on your other devices with online and offline status" />
            <div style={{ marginTop: 16, maxWidth: 320 }}>
              <Shot name="phone-printers" alt="The phone's Printers screen with a Share this phone's printers switch" w={1080} h={2274} />
            </div>
          </div>
          <div className="col-b">
            <ul className="row-list">
              <li data-rv>
                <h3>Printers show up everywhere</h3>
                <p>
                  Every signed-in device lists the printers it can reach and checks in every few seconds. On the print screen you
                  see “On this device” and “On your other devices”, with who is online.
                </p>
              </li>
              <li data-rv>
                <h3>You press Print</h3>
                <p>The label goes up as a file, with pages, copies and darkness. You see Sending, then Waiting, then Printing.</p>
              </li>
              <li data-rv>
                <h3>The other device prints it</h3>
                <p>It uses its own printer settings and reports back: queued, printing, done, failed or cancelled.</p>
              </li>
              <li data-rv>
                <h3>Offline? It waits</h3>
                <p>If the receiving device is offline, the job waits up to 30 minutes for LL Studio to open there.</p>
              </li>
            </ul>
          </div>
        </div>
      </section>

      <section className="band on-field" style={{ background: "var(--field-3)" }} aria-labelledby="pa-sync">
        <h2 id="pa-sync" className="h2" data-rv>
          What stays in sync
        </h2>
        <div className="cols">
          <div className="col-a">
            <ul className="dotlist" data-rv>
              <li>Templates, including their pictures</li>
              <li>Printers and their settings</li>
              <li>App settings</li>
              <li>Data files</li>
              <li>Print history</li>
            </ul>
          </div>
          <div className="col-b body" data-rv>
            <p>
              Everything is kept on the device first, so the app works fully offline. Changes go up a few seconds after an edit and
              come down on the other devices without you doing anything. Fonts come from a shared online library each device downloads from.
            </p>
            <p>
              If two devices edit the same label, the later change wins. Deleted items leave a marker so a deletion reaches your other devices too.
            </p>
          </div>
        </div>
      </section>

      <section className="band" aria-labelledby="pa-need">
        <h2 id="pa-need" className="h2" data-rv>
          What has to be true
        </h2>
        <div className="cols">
          <div className="col-a lead" data-rv>
            Honest limits, so you can plan around them.
          </div>
          <div className="col-b">
            <ul className="row-list">
              <li data-rv>
                <h3>Same account, online</h3>
                <p>Both devices are signed in to the same account and have internet.</p>
              </li>
              <li data-rv>
                <h3>LL Studio is open</h3>
                <p>The app must be running on the device that holds the printer. On Windows it runs quietly in the background; Android can pause apps, so keep it open on a counter phone. Background running on macOS and Linux is coming soon.</p>
              </li>
              <li data-rv>
                <h3>Sharing is on</h3>
                <p>“Share this phone’s printers” on the phone, or the sharing setting on the PC. Both are on by default.</p>
              </li>
              <li data-rv>
                <h3>Latency</h3>
                <p>Usually a few seconds, up to about 20, depending on when the receiving device last checked in.</p>
              </li>
            </ul>
          </div>
        </div>
      </section>

      <section className="band" aria-labelledby="pa-use" style={{ background: "var(--surface)" }}>
        <h2 id="pa-use" className="h2" data-rv>
          Where people use it
        </h2>
        <ul className="row-list pad" style={{ marginTop: 48 }}>
          <li data-rv>
            <h3>Head office to branch</h3>
            <p>Design price labels at your desk and print them on the printer in the shop across town.</p>
          </li>
          <li data-rv>
            <h3>Counter phone, shared printer</h3>
            <p>A cheap Bluetooth printer on a phone at the counter, used by the PC in the back room.</p>
          </li>
          <li data-rv>
            <h3>Warehouse and packing</h3>
            <p>Anyone with the app prints shipping and asset labels to the printer at their station.</p>
          </li>
        </ul>
        <p className="muted body" style={{ marginTop: 24 }}>
          Scenarios, not customer stories. For how your data is protected, read the{" "}
          <Link href="/security" className="link">
            security page
          </Link>
          .
        </p>
      </section>

      <CtaBand />
    </>
  );
}
