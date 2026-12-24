// Where accounts live: sign-in, the account pages and billing are a separate app (the
// portal) at its own address. Set NEXT_PUBLIC_PORTAL_URL when deploying.
// The community edition's source code. Set NEXT_PUBLIC_REPO_URL when deploying.
export const REPO = (process.env.NEXT_PUBLIC_REPO_URL ?? "https://github.com/p2labelstudio/ll-studio").replace(/\/$/, "");

export const PORTAL = (process.env.NEXT_PUBLIC_PORTAL_URL ?? "https://app.p2label.com").replace(/\/$/, "");

/** Where else the apps are listed. Google Play shows once NEXT_PUBLIC_PLAY_LIVE is "true". */
export const STORES = {
  play: "https://play.google.com/store/apps/details?id=com.p2label.llstudio",
  playLive: process.env.NEXT_PUBLIC_PLAY_LIVE === "true",
  orion: "https://rookieenough.github.io/Orion-Data/app/?id=ll-studio",
  obtainium: `https://apps.obtainium.imranr.dev/redirect?r=obtainium://add/${REPO}`,
};

/** Whether paid plans can be bought yet. Off until payments launch: the site shows prices as a
 *  preview and every plan button leads to the free download instead of a purchase. */
export const BILLING_OPEN = process.env.NEXT_PUBLIC_BILLING_OPEN === "true";

/** Where LL Studio is listed (see CLAUDE.md). Shown in the footer and named in the structured data. */
export const LISTINGS: [name: string, url: string][] = [
  ["G2", "https://www.g2.com/products/ll-studio/reviews"],
  ["Capterra", "https://www.capterra.com/p/10307537/LL-Studio/"],
  ["GetApp", "https://www.getapp.com/all-software/a/ll-studio/"],
  ["Software Advice", "https://www.softwareadvice.com/product/814863-LL-Studio/"],
  ["Product Hunt", "https://www.producthunt.com/posts/ll-studio"],
  ["AlternativeTo", "https://alternativeto.net/software/ll-studio/"],
  ["YouTube", "https://www.youtube.com/@P2Label-ll-studio"],
  ["LinkedIn", "https://www.linkedin.com/company/p2label/"],
];

/** Our NxGn Tools listing and its launch day there (queue #7442); move the date if theirs moves. */
export const NXGN = { url: "https://www.nxgntools.com/tools/ll-studio?utm_source=ll-studio", launch: "2029-01-01T00:00:00Z" };

/** Where people who use LL Studio can review it. */
export const REVIEW = {
  g2: "https://www.g2.com/products/ll-studio/take_survey",
  capterra: "https://www.capterra.com/p/10307537/LL-Studio/",
};

/** The 55-second tour: on YouTube, and the same file served from this site. */
export const TOUR = { youtube: "https://www.youtube.com/watch?v=-O-mYKZFXUQ", id: "-O-mYKZFXUQ" };

/** The 6-minute guide to the label designer, on YouTube. */
export const DESIGNER_VIDEO = { youtube: "https://www.youtube.com/watch?v=47NsL2oaclU", id: "47NsL2oaclU" };

/** Product Hunt launch day (00:01 to 23:59 Pacific, 17 December 2026). */
export const LAUNCH = {
  url: "https://www.producthunt.com/posts/ll-studio",
  from: "2026-12-17T08:01:00Z",
  to: "2026-12-18T08:00:00Z",
};

/** Who makes LL Studio: the About page and the structured data. */
export const FOUNDERS: { name: string; url?: string }[] = [
  { name: "Suvam Sinha", url: "https://suvam.is-a.dev/" },
  { name: "Akash Paul" },
];
