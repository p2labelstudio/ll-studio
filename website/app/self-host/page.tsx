import type { Metadata } from "next";
import Link from "next/link";
import Code from "@/components/Code";
import PageHead from "@/components/PageHead";
import { REPO } from "@/lib/site";

export const metadata: Metadata = {
  title: "Run your own server",
  description: "The LL Studio community server: sync, printing through your other devices and a shared team library, on hardware you control. Free and open source.",
};

const RAW = REPO.replace("https://github.com/", "https://raw.githubusercontent.com/") + "/main/server/docker";

export default function SelfHost() {
  return (
    <>
      <PageHead
        title="Run your own server."
        lead="LL Studio is open source. Your own server keeps your PCs and phones in sync, lets one device print on another's printer, and gives your team a shared label library. Free, with no limits."
        color="var(--field-2)"
      >
        <Link href="/docs/server" className="btn">
          Read the install guide
        </Link>
        <a href={REPO} className="btn btn-ghost">
          Source on GitHub
        </a>
      </PageHead>
      <section className="band">
        <div className="prose">
          <h2>Five minutes with Docker</h2>
          <p>On a PC, NAS, Raspberry Pi 4/5 or small cloud server:</p>
          <Code label="Install and start the server">{`mkdir llstudio-server && cd llstudio-server
curl -fsSLO ${RAW}/docker-compose.yml
curl -fsSLO ${RAW}/setup.sh
sh setup.sh && docker compose up -d`}</Code>
          <p>
            Then, in LL Studio, choose <strong>Your own server</strong> and enter the address setup printed. The first account becomes the
            owner. Windows, settings and troubleshooting: <Link href="/docs/server">the full guide</Link>.
          </p>

          <h2>Everything else</h2>
          <ul>
            <li>
              <Link href="/docs/apps">Download the community apps</Link> for Windows, Linux and Android.
            </li>
            <li>
              <Link href="/docs/configure">Settings</Link>: who can sign up, invitation email, Postgres.
            </li>
            <li>
              <Link href="/docs/remote">Reach it from anywhere</Link> with Tailscale, a Cloudflare Tunnel or HTTPS.
            </li>
            <li>
              <Link href="/docs/operate">Backups, upgrades and admin</Link>.
            </li>
            <li>
              <Link href="/docs/build">Build from source</Link> and <Link href="/docs/publish">publish your own builds</Link>.
            </li>
          </ul>

          <h2>Community or Cloud</h2>
          <ul>
            <li>The community server has no limits on printers, devices or labels, and a team of owners and editors.</li>
            <li>
              LL Studio Cloud needs no server and adds roles, the activity and print logs, live Google Sheets and shop orders, scheduled
              printing, the Print API and single sign-on. Outgrown your server? <Link href="/docs/cloud">Move to Cloud</Link>.
            </li>
          </ul>
        </div>
      </section>
    </>
  );
}
