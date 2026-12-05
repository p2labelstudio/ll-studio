import type { Metadata } from "next";
import Link from "next/link";
import { docs } from "@/lib/docs";
import { REPO } from "@/lib/site";

export const metadata: Metadata = {
  title: "Developer docs",
  description: "Run your own LL Studio server, connect the apps, build from source and publish your own builds. Free and open source.",
};

export default function DocsHome() {
  return (
    <>
      <h1>Developer docs</h1>
      <p className="docs-lead">
        LL Studio is open source. The <b>community edition</b> is free: the full designer, every printer driver, BarTender and Weida
        files, and data printing. Add your own server and your PCs and phones stay in sync, one device prints on another&rsquo;s printer,
        and your team shares a label library, with no limits.
      </p>

      <h2>Which guide do you need?</h2>
      <ul className="docs-paths">
        <li>
          <b>Just design and print on one computer.</b> No server needed: <Link href="/docs/apps">download the community app</Link> and
          start.
        </li>
        <li>
          <b>Sync and print across your devices, or work as a team.</b> <Link href="/docs/server">Install the server</Link> on a PC,
          NAS, Raspberry Pi or small cloud machine, then <Link href="/docs/apps">connect the apps</Link>.
        </li>
        <li>
          <b>Change the code, or ship your own builds.</b> <Link href="/docs/build">Build from source</Link>, then{" "}
          <Link href="/docs/publish">publish your own releases</Link>.
        </li>
        <li>
          <b>Rather not run a server at all?</b> <Link href="/pricing">LL Studio Cloud</Link> does it for you.
        </li>
      </ul>

      {docs.slice(1).map((group) => (
        <section key={group.title} aria-labelledby={`g-${group.title}`}>
          <h2 id={`g-${group.title}`}>{group.title}</h2>
          <ul className="docs-cards">
            {group.pages.map((p) => (
              <li key={p.href}>
                <Link href={p.href}>
                  <b>{p.title}</b>
                  <span>{p.blurb}</span>
                </Link>
              </li>
            ))}
          </ul>
        </section>
      ))}

      <h2>Community or Cloud</h2>
      <div className="tablewrap" tabIndex={0} role="region" aria-labelledby="cmp-caption">
        <table className="compare docs-table">
          <caption id="cmp-caption" className="sr-only">
            The community edition compared with LL Studio Cloud
          </caption>
          <thead>
            <tr>
              <th scope="col">
                <span className="sr-only">Feature</span>
              </th>
              <th scope="col">Community</th>
              <th scope="col">Cloud</th>
            </tr>
          </thead>
          <tbody>
            <tr>
              <th scope="row">Designer, all printer drivers, BarTender and Weida files, CSV and Excel</th>
              <td>Yes</td>
              <td>Yes</td>
            </tr>
            <tr>
              <th scope="row">Sync, printing through other devices, shared library</th>
              <td>With your server</td>
              <td>Included</td>
            </tr>
            <tr>
              <th scope="row">Printers, devices, labels</th>
              <td>Unlimited</td>
              <td>By plan</td>
            </tr>
            <tr>
              <th scope="row">Roles, activity and print logs, live data, schedules, Print API, single sign-on</th>
              <td>No</td>
              <td>Business and up</td>
            </tr>
            <tr>
              <th scope="row">Price</th>
              <td>Free (AGPL-3.0)</td>
              <td>Paid plans, coming soon</td>
            </tr>
          </tbody>
        </table>
      </div>
      <p>
        The source is on <a href={REPO}>GitHub</a>. These guides follow the repository&rsquo;s own READMEs.
      </p>
    </>
  );
}
