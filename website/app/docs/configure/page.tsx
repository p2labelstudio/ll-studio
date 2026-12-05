import type { Metadata } from "next";
import Code from "@/components/Code";

export const metadata: Metadata = {
  title: "Server settings",
  description: "Configure the LL Studio community server: sign-ups, invitation email, the public address, Postgres and versions.",
};

const settings: [string, string][] = [
  ["SIGNUPS=invite", "The default. The first account, then only invited addresses. open: anyone who reaches the server. closed: nobody (add people with the admin commands)."],
  ["PUBLIC_URL", "The address devices use, e.g. http://192.168.1.20:3210. Setup writes this machine's network address; change it for HTTPS or a tunnel."],
  ["PUBLIC_SITE_URL", "The same for the HTTP endpoints on port 3211, e.g. http://192.168.1.20:3211."],
  ["SMTP_URL", "Sends invitations and password-reset codes, e.g. smtps://user:password@mail.example.com:465."],
  ["RESEND_API_KEY", "Instead of SMTP: sends email through Resend."],
  ["EMAIL_FROM", "The sender, e.g. LL Studio <labels@example.com>. Needed with SMTP_URL or RESEND_API_KEY."],
  ["INVITE_LINK_BASE", "Optional: invitations carry a link instead of only a code."],
  ["POSTGRES_URL", "Optional: keep the data in Postgres instead of the built-in SQLite."],
  ["LLSTUDIO_VERSION", "Pin the LL Studio functions to a release (e.g. 0.8.0) instead of latest."],
  ["CONVEX_VERSION", "Pin the Convex backend version instead of latest."],
  ["PORT, SITE_PROXY_PORT", "Other host ports than 3210 and 3211."],
];

export default function Configure() {
  return (
    <>
      <h1>Settings</h1>
      <p className="docs-lead">
        Settings live in <code>.env</code> next to <code>docker-compose.yml</code>. After changing one, apply it:
      </p>
      <Code label="Apply changed settings">{`docker compose up -d`}</Code>

      <div className="tablewrap" tabIndex={0} role="region" aria-labelledby="settings-caption">
        <table className="compare docs-table">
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

      <h2>Email for invitations and password resets</h2>
      <p>
        Without email the server still works: invitations show a code in the app that you pass on yourself, and the owner resets passwords
        with the admin commands. With email, add for example:
      </p>
      <Code label="Example email settings">{`SMTP_URL=smtps://labels%40example.com:app-password@smtp.example.com:465
EMAIL_FROM=LL Studio <labels@example.com>`}</Code>
      <p>Characters such as @ in the user name or password are written %40 and so on (URL encoding).</p>

      <h2>The Convex dashboard</h2>
      <p>Optional: browse data, logs and settings in a browser.</p>
      <Code label="Start the dashboard">{`docker compose --profile dashboard up -d`}</Code>
      <p>
        Open <code>http://&lt;machine&gt;:6791</code> and paste <code>ADMIN_KEY</code> from <code>.env</code>.
      </p>
    </>
  );
}
