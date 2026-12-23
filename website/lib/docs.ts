// The developer docs (app/docs/), in reading order. The sidebar, the next/previous links at
// the foot of each page and the overview's cards all come from this list.
export type DocPage = { href: string; title: string; blurb: string };

export const docs: { title: string; pages: DocPage[] }[] = [
  {
    title: "Start here",
    pages: [{ href: "/docs", title: "Overview", blurb: "What the community edition is, and which guide you need." }],
  },
  {
    title: "Run your own server",
    pages: [
      { href: "/docs/server", title: "Install the server", blurb: "Docker, two files, five minutes. Then the first account." },
      { href: "/docs/apps", title: "Connect the apps", blurb: "Download the community apps and sign in to your server." },
      { href: "/docs/configure", title: "Settings", blurb: "Who can sign up, email for invitations, Postgres, versions." },
      { href: "/docs/remote", title: "Reach it from anywhere", blurb: "Tailscale, a Cloudflare Tunnel or HTTPS behind a proxy." },
      { href: "/docs/operate", title: "Backups, upgrades, admin", blurb: "Keep it safe, keep it current, manage people." },
    ],
  },
  {
    title: "Build it yourself",
    pages: [
      { href: "/docs/build", title: "Build from source", blurb: "The desktop app, Android, the server image and this website." },
      { href: "/docs/publish", title: "Publish your own builds", blurb: "Your own releases, updates and downloads, on GitHub." },
    ],
  },
  {
    title: "With other software",
    pages: [{ href: "/docs/automation", title: "Print from other software", blurb: "A file your ERP drops in a folder, the Print API and webhooks. On LL Studio Cloud." }],
  },
  {
    title: "Moving on",
    pages: [{ href: "/docs/cloud", title: "Switch to LL Studio Cloud", blurb: "From the community app or your own server, on a PC, a phone or for a whole team." }],
  },
];

export const allDocs: DocPage[] = docs.flatMap((g) => g.pages);
