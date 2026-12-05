import type { Metadata } from "next";
import Code from "@/components/Code";
import { REPO } from "@/lib/site";

export const metadata: Metadata = {
  title: "Backups, upgrades and admin",
  description: "Back up and restore the LL Studio community server, upgrade it, and manage accounts with the owner's commands.",
};

export default function Operate() {
  return (
    <>
      <h1>Backups, upgrades, admin</h1>
      <p className="docs-lead">
        The commands below use the Convex command line, from any computer that can reach the server. Set it up once in an empty folder:
      </p>
      <Code label="Set up the admin tools">{`npm init -y >/dev/null && npm install convex
printf "CONVEX_SELF_HOSTED_URL=http://127.0.0.1:3210\\nCONVEX_SELF_HOSTED_ADMIN_KEY=<ADMIN_KEY from .env>\\n" > .env.local`}</Code>
      <p>
        Use the server&rsquo;s address instead of <code>127.0.0.1</code> when working from another computer. In a clone of the repository,
        the <code>server/</code> folder is already set up: add <code>.env.local</code> there and run <code>npm install</code>.
      </p>

      <h2>Back up</h2>
      <Code label="Back up data and files">{`npx convex export --include-file-storage --path backup.zip`}</Code>
      <p>
        Do this on a schedule (cron, Task Scheduler) and keep copies off the machine. Keep <code>.env</code> with them. Restore onto a fresh
        server with:
      </p>
      <Code label="Restore a backup">{`npx convex import --replace-all backup.zip`}</Code>
      <p>
        Or stop the server and copy the <code>llstudio_data</code> Docker volume.
      </p>

      <h2>Upgrade</h2>
      <Code label="Upgrade to the latest release">{`docker compose pull
docker compose up -d`}</Code>
      <p>
        The install step puts the new functions in place; your data stays. Release notes are on{" "}
        <a href={`${REPO}/releases`}>GitHub</a> and on <a href="/changelog">What&rsquo;s new</a>. To stay on one release, set{" "}
        <code>LLSTUDIO_VERSION</code> in <code>.env</code>. Working from a clone? <code>git pull</code>, then{" "}
        <code>docker compose up -d --build</code>.
      </p>

      <h2>Manage people</h2>
      <Code label="The owner's commands">{`npx convex run admin:accounts                                            # everyone on the server
npx convex run auth:createAccount '{"email":"a@b.c","password":"…"}'      # add someone
npx convex run admin:addToTeam '{"email":"a@b.c","teamOf":"owner@b.c"}'   # put them in your team
npx convex run auth:setPasswordAdmin '{"email":"a@b.c","password":"…"}'   # reset a password
npx convex run admin:setDisabled '{"email":"a@b.c","disabled":true}'      # lock someone out`}</Code>
      <p>Most of this is also in the app, for the owner: Account › Team.</p>

      <h2>Fonts for every device</h2>
      <p>
        The apps can download open-licence fonts from your server. To fill its library, in a clone of the repository, from{" "}
        <code>server/</code>:
      </p>
      <Code label="Upload the font library">{`sh tools/fetch-fonts.sh
node tools/upload-fonts.mjs`}</Code>
    </>
  );
}
