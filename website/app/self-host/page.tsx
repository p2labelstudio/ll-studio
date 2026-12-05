import type { Metadata } from "next";
import PageHead from "@/components/PageHead";
import { REPO } from "@/lib/site";

export const metadata: Metadata = {
  title: "Run your own server",
  description: "The LL Studio community server: sync, printing through your other devices and a shared team library, on hardware you control. Free and open source.",
};


/** A command to copy. The block scrolls sideways on small screens, also from the keyboard. */
function Code({ label, children }: { label: string; children: string }) {
  return (
    <div className="codeblock" tabIndex={0} role="region" aria-label={label}>
      <pre>
        <code>{children}</code>
      </pre>
    </div>
  );
}

const settings: [string, string][] = [
  ["SIGNUPS=invite", "The default. The first account, then only invited addresses. open: anyone who reaches the server. closed: nobody."],
  ["PUBLIC_URL", "The address your devices use, e.g. http://192.168.1.20:3210. Setup writes your network address."],
  ["SMTP_URL or RESEND_API_KEY, with EMAIL_FROM", "Sends invitations and password-reset codes."],
  ["POSTGRES_URL", "Keep the data in Postgres instead of the built-in SQLite."],
];

export default function SelfHost() {
  return (
    <>
      <PageHead
        title="Run your own server."
        lead="LL Studio is open source. The community server keeps your PCs and phones in sync, lets one device print on another's printer, and gives your team a shared label library, on hardware you control."
        color="var(--field-2)"
      />
      <section className="band">
        <div className="prose">
          <h2>What you need</h2>
          <p>
            A computer that stays on: a spare PC, a NAS, a Raspberry Pi 4 or 5, or a small cloud server, with Docker. The server runs on
            self-hosted Convex, an open-source database and backend.
          </p>
          <h2>The apps</h2>
          <p>
            Community builds for Windows, Linux and Android are on{" "}
            <a href={`${REPO}/releases/latest`}>GitHub releases</a>. They update themselves, like the Cloud apps.
          </p>
          <h2>Start it</h2>
          <Code label="Commands to start the server">{`git clone ${REPO}
cd ll-studio/server/docker
./setup.sh            # Windows: .\\setup.ps1  (once)
docker compose up -d`}</Code>
          <p>
            In LL Studio, choose <strong>Your own server</strong> when signing in, and enter the address setup printed, for example{" "}
            <code>http://192.168.1.20:3210</code>. The first account becomes the server&rsquo;s owner; after that, only people you invite
            can join.
          </p>
          <h2>Settings</h2>
          <p>Put these in the .env file next to docker-compose.yml, then run docker compose up -d again.</p>
        </div>
        <div className="tablewrap" tabIndex={0} role="region" aria-labelledby="settings-caption">
          <table className="compare">
            <caption id="settings-caption" className="sr-only">
              Server settings
            </caption>
            <thead>
              <tr>
                <th scope="col">Setting</th>
                <th scope="col">What it does</th>
              </tr>
            </thead>
            <tbody>
              {settings.map(([name, what]) => (
                <tr key={name}>
                  <th scope="row">
                    <code>{name}</code>
                  </th>
                  <td>{what}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
        <div className="prose">
          <h2>Away from home or the shop</h2>
          <p>
            Without opening ports on your router: Tailscale on the server and each device, or a Cloudflare Tunnel, or a reverse proxy
            with HTTPS such as Caddy.
          </p>
          <h2>Moving to LL Studio Cloud later</h2>
          <p>
            Outgrown your own server? Each person can sign out, choose LL Studio Cloud and sign up: what is on their device
            comes along. To move the whole team with its shared library in one go, export the server with{" "}
            <code>npx convex export --include-file-storage --path llstudio-export.zip</code> and send the file to us. Everyone
            keeps their address and password, and the team starts the Cloud trial.
          </p>
          <h2>Community or Cloud</h2>
          <ul>
            <li>The community server has no limits on printers, devices or labels, and a team of owners and editors.</li>
            <li>
              LL Studio Cloud needs no server and adds roles, the activity and print logs, live Google Sheets and shop orders,
              scheduled printing, the Print API and single sign-on.
            </li>
          </ul>
        </div>
      </section>
    </>
  );
}
