import type { Metadata } from "next";
import Link from "next/link";
import Code from "@/components/Code";

export const metadata: Metadata = {
  title: "Move to LL Studio Cloud",
  description: "Move from your own LL Studio server to LL Studio Cloud, one person at a time or the whole team with its library.",
};

export default function MoveToCloud() {
  return (
    <>
      <h1>Move to LL Studio Cloud</h1>
      <p className="docs-lead">
        When running a server stops being worth it, or you want roles, activity and print logs, live data, schedules and the Print API,
        move to <Link href="/pricing">LL Studio Cloud</Link>. Nothing changes on your server until you switch it off.
      </p>

      <h2>One person at a time</h2>
      <p>
        In LL Studio, open the account page, sign out, choose <b>LL Studio Cloud</b> and create an account. Everything on that device
        (labels kept in the cloud, printers, settings, data files) goes up with the next sync. Do the same on your other devices.
      </p>

      <h2>The whole team, with its shared library</h2>
      <p>Export the server, with its files, using the admin tools from <Link href="/docs/operate">Backups, upgrades, admin</Link>:</p>
      <Code label="Export the server">{`npx convex export --include-file-storage --path llstudio-export.zip`}</Code>
      <p>
        <Link href="/contact?topic=selfhost">Write to us</Link> and we will tell you where to send the file. Everyone keeps their email
        address and password, and the team starts the Cloud trial. People whose address already has a Cloud account keep it and join the
        team from there.
      </p>
      <p>Keep your server running until everyone has signed in to Cloud.</p>
    </>
  );
}
