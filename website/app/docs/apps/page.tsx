import type { Metadata } from "next";
import Link from "next/link";
import { REPO } from "@/lib/site";

export const metadata: Metadata = {
  title: "Connect the apps",
  description: "Download the LL Studio community apps for Windows, Linux and Android and sign in to your own server.",
};

export default function ConnectApps() {
  return (
    <>
      <h1>Connect the apps</h1>
      <p className="docs-lead">
        The community apps are free builds from the open-source code. They work on their own; with your server they sync and print
        across devices.
      </p>

      <h2>Download</h2>
      <p>
        Every release is on <a href={`${REPO}/releases/latest`}>GitHub releases</a>, with its notes:
      </p>
      <ul>
        <li>
          <b>Windows 10 and 11:</b> <code>LL-Studio-community-…-windows-x64-setup.exe</code> installs without administrator rights. To run it without
          installing, take the <code>.zip</code>, unzip it anywhere and run <code>LL Studio.exe</code> (keep <code>pdfium.dll</code> next to
          it).
        </li>
        <li>
          <b>Linux (64-bit):</b> <code>LL-Studio-community-…-linux-x64.tar.gz</code>. Unpack it and run <code>./ll-studio</code>. Ubuntu
          24.04, Debian 12, Fedora 38 or newer.
        </li>
        <li>
          <b>Android 8.0 and newer:</b> <code>…-android-universal.apk</code> fits every phone; the <code>arm64-v8a</code> one is smaller and
          fits almost all of them. Allow installing from your browser when Android asks.
        </li>
      </ul>
      <p>
        The apps check for new versions themselves and offer to update. Every update is signed, and the apps refuse one that is not.
      </p>

      <h2>Sign in to your server</h2>
      <ol>
        <li>
          Open the account page: on the PC, <b>Templates › Account</b>; on the phone, the account card at the top of <b>Settings</b>.
        </li>
        <li>
          Choose <b>Your own server</b> and enter its address, for example <code>http://192.168.1.20:3210</code>.
        </li>
        <li>The first account on a new server becomes its owner. Everyone else needs an invitation from the owner first.</li>
        <li>Sign in with the same account on every device you use.</li>
      </ol>

      <h2>Printing through another device</h2>
      <p>
        A printer connected to one device (a USB printer on the PC, a Bluetooth printer paired with a phone) can print jobs sent from your
        other devices. The device with the printer has to be on, with LL Studio running. <Link href="/print-anywhere">Print anywhere</Link>{" "}
        explains how it works.
      </p>

      <h2>The official apps</h2>
      <p>
        The downloads on <Link href="/download">p2label.com</Link> are the official builds for LL Studio Cloud. They can also sign in to your
        own server, under the same <b>Your own server</b> choice.
      </p>
    </>
  );
}
