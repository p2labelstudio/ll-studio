// Where accounts live: sign-in, the account pages and billing are a separate app (the
// portal) at its own address. Set NEXT_PUBLIC_PORTAL_URL when deploying.
// The community edition's source code. Set NEXT_PUBLIC_REPO_URL when deploying.
export const REPO = (process.env.NEXT_PUBLIC_REPO_URL ?? "https://github.com/p2labelstudio/ll-studio").replace(/\/$/, "");

export const PORTAL = (process.env.NEXT_PUBLIC_PORTAL_URL ?? "https://app.p2label.com").replace(/\/$/, "");

/** Whether paid plans can be bought yet. Off until payments launch: the site shows prices as a
 *  preview and every plan button leads to the free download instead of a purchase. */
export const BILLING_OPEN = process.env.NEXT_PUBLIC_BILLING_OPEN === "true";
