import type { Metadata } from "next";
import Link from "next/link";
import Code from "@/components/Code";

const PORTAL = process.env.NEXT_PUBLIC_PORTAL_URL || "https://app.p2label.com";

export const metadata: Metadata = {
  title: "Switch to LL Studio Cloud",
  description:
    "Move from the community app, or from your own LL Studio server, to LL Studio Cloud: on a PC, on a phone, or the whole team with its shared library.",
};

export default function MoveToCloud() {
  return (
    <>
      <h1>Switch to LL Studio Cloud</h1>
      <p className="docs-lead">
        LL Studio Cloud runs the server for you and adds roles, the activity and print logs, live data, schedules, the Print API and single
        sign-on. It uses its own app, the LL Studio Cloud edition, which installs beside the community app. Nothing is deleted: the community
        app and your server keep working until you stop them.
      </p>

      <h2>1. Get the Cloud app and an account</h2>
      <ol>
        <li>
          <a href={`${PORTAL}/signup`}>Create an account</a> (every new account starts with 14 days of Business), or{" "}
          <a href={`${PORTAL}/login`}>sign in</a>.
        </li>
        <li>
          Open <a href={`${PORTAL}/account/download`}>Your account › Download</a> and install the app for each PC and phone.
          <ul>
            <li>Windows and Linux: unpack it into a folder of its own. The community app stays where it is.</li>
            <li>Android: it is a separate app, so both are on the phone and the community app keeps its labels.</li>
          </ul>
        </li>
        <li>
          Open the Cloud app, go to <b>Templates › Account</b>, keep <b>LL Studio Cloud</b> chosen and sign in.
        </li>
      </ol>

      <h2>2. Bring your labels</h2>
      <p>Pick the case that matches how you used the community app.</p>

      <h3>On a PC, without a server</h3>
      <p>
        Nothing to do. Both apps read the same folders, so your saved labels, data files and templates are already in the Cloud app. New
        labels sync to your other devices by themselves. For the ones you already have, go to <b>Templates › Account</b> and click{" "}
        <b>Sync all of them</b>.
      </p>

      <h3>On a phone, without a server</h3>
      <p>The two apps can't see each other's files on Android, so each label is passed across once:</p>
      <ol>
        <li>
          In the community app (named <b>LL Studio Community</b> from version 0.8.1), open a label's menu in Templates and choose{" "}
          <b>Share › As a label file</b>. Pick <b>LL Studio</b>, the Cloud app, in the share sheet, and it opens there.
        </li>
        <li>
          Many labels? Share them to Files or Google Drive instead, then in the Cloud app open Templates, tap the import button and choose
          them.
        </li>
        <li>To have them on all your devices, open <b>Settings › Account</b> and tap <b>Sync them</b>. New labels sync by themselves.</li>
      </ol>
      <p>If the same labels are already on a PC, it is quicker to sync them there: they then appear on the phone by themselves.</p>

      <h3>With your own server</h3>
      <p>The Cloud app can still sign in to your server, which makes the move one sign-in on each device:</p>
      <ol>
        <li>
          In the Cloud app, go to <b>Templates › Account</b>, choose <b>Your own server</b>, enter its address and sign in. Your labels,
          printers and data files come down from the server.
        </li>
        <li>
          Sign out, choose <b>LL Studio Cloud</b> and sign in (or create the account). Everything on the device goes up to Cloud with the
          next sync.
        </li>
        <li>Do the same on your other devices; a label that is already in Cloud is not copied twice.</li>
      </ol>

      <h2>The whole team, with its shared library</h2>
      <p>
        For a team, we move the server for you, so everyone keeps their email address and password and the team keeps its shared library.
        Export the server, with its files, using the admin tools from <Link href="/docs/operate">Backups, upgrades, admin</Link>:
      </p>
      <Code label="Export the server">{`npx convex export --include-file-storage --path llstudio-export.zip`}</Code>
      <p>
        <Link href="/contact?topic=selfhost">Write to us</Link> and we will tell you where to send the file. The team starts the Cloud trial.
        People whose address already has a Cloud account keep it and join the team from there. Then each person installs the Cloud app and
        signs in, as in step 1.
      </p>
      <p>Keep your server running until everyone has signed in to Cloud.</p>

      <h2>Afterwards</h2>
      <ul>
        <li>The Cloud app updates itself. You can uninstall the community app once nothing is left in it.</li>
        <li>
          Questions, or a team larger than a few people? <Link href="/contact">Write to us</Link> and we will help with the move.
        </li>
      </ul>
    </>
  );
}
