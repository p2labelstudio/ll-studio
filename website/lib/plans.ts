/**
 * Plan catalogue for the marketing site.
 * Source of truth should become the Convex "plan catalogue" endpoint; until the
 * backend exposes it, these numbers mirror the agreed plan matrix.
 */

export type PlanId = "free" | "solo" | "team" | "business" | "enterprise";

export type Plan = {
  id: PlanId;
  name: string;
  /** price per month when billed yearly; null = custom */
  yearly: number | null;
  /** price per month when billed monthly; null = custom */
  monthly: number | null;
  who: string;
  /** Computers and phones that print on printers of their own, each on any number; null = unlimited. */
  stations: number | null;
  editors: number | null;
  extraStation: number | null; // per month
  extraEditor?: number | null; // per month
  yearlyTotal?: number; // per year
  from?: number; // enterprise "from" price per month
  inr?: { yearly: number | null; monthly: number | null; yearlyTotal?: number; extraStation?: number; extraEditor?: number; from?: number };
  blurb: string;
  includes: string[];
  cta: string;
};

export const TRIAL_DAYS = 14;
export const TRIAL_PLAN = "Business";

export const plans: Plan[] = [
  {
    id: "free",
    name: "Free",
    yearly: 0,
    monthly: 0,
    who: "Try it on your own",
    stations: 2,
    editors: 1,
    extraStation: null,
    blurb:
      "Two computers or phones that print, on as many printers as you have. One editor and three templates. No account sync, no printing through other devices.",
    includes: ["Unlimited printers", "2 print stations", "1 editor", "2 devices", "3 templates", "Community support"],
    cta: "Start free",
  },
  {
    id: "solo",
    inr: { yearly: 399, monthly: 499, yearlyTotal: 3990 },
    name: "Solo",
    yearly: 9,
    monthly: 12,
    who: "One person, any number of printers",
    stations: 2,
    editors: 1,
    extraStation: null,
    blurb:
      "Everything a one-person business needs: unlimited templates, the ready-made template library, cloud sync between your PC and phone, and basic data-linked printing from a spreadsheet.",
    includes: [
      "Unlimited printers",
      "2 print stations",
      "1 editor",
      "3 devices",
      "Unlimited templates",
      "Ready-made template library",
      "Cloud sync",
      "Spreadsheet printing",
      "Email support",
    ],
    cta: "Choose Solo",
  },
  {
    id: "team",
    inr: { yearly: 1499, monthly: 1799, yearlyTotal: 14990, extraStation: 499, extraEditor: 399 },
    name: "Team",
    yearly: 29,
    monthly: 35,
    who: "A small shop or workshop",
    stations: 5,
    editors: 3,
    extraStation: 10,
    blurb:
      "Print from any device to any printer in the building. Three editors design the labels, and everyone else on the team prints them for free.",
    includes: [
      "Unlimited printers",
      "5 print stations",
      "3 editors",
      "Unlimited print-only users",
      "Unlimited devices (fair use)",
      "Print through other devices",
      "Shared template library",
      "Basic roles",
      "30 days of print history",
    ],
    cta: "Choose Team",
  },
  {
    id: "business",
    inr: { yearly: 3999, monthly: 4799, yearlyTotal: 39990, extraStation: 299, extraEditor: 299 },
    name: "Business",
    yearly: 79,
    monthly: 95,
    who: "Several sites and teams",
    stations: 10,
    editors: 10,
    extraStation: 6,
    blurb:
      "Full roles and permissions, a year of print history and audit trail, and printing straight from your ERP or shop: the Print API or a file in a folder. This is the plan every new account gets for its 14-day trial.",
    includes: [
      "Unlimited printers",
      "10 print stations",
      "10 editors",
      "Unlimited print-only users",
      "Unlimited devices",
      "Full roles and permissions",
      "1 year of audit log and print history",
      "Print API, webhooks and file drop",
      "Priority support",
    ],
    cta: "Choose Business",
  },
  {
    id: "enterprise",
    inr: { yearly: null, monthly: null, from: 15000 },
    name: "Enterprise",
    yearly: null,
    monthly: null,
    who: "Organisations at scale",
    stations: null,
    editors: null,
    extraStation: null,
    blurb:
      "Unlimited print stations, printers and editors, single sign-on, API, a service-level agreement and the data retention your policy asks for. Priced to your size, from about $250 a month.",
    includes: [
      "Unlimited stations, printers and editors",
      "Single sign-on",
      "API access",
      "Custom retention",
      "Service-level agreement",
      "Onboarding help",
    ],
    cta: "Talk to us",
  },
];

export const planById = (id: PlanId) => plans.find((p) => p.id === id)!;

/** Cheapest plan that fits the given print stations and editors, with any station add-ons. */
export function recommend(stations: number, editors: number, list: Plan[] = plans) {
  const candidates = list
    .filter((p) => p.yearly !== null && p.id !== "enterprise")
    .map((p) => {
      const editorOk = p.editors === null || editors <= p.editors;
      let extra = 0;
      let stationOk = p.stations === null || stations <= p.stations;
      if (!stationOk && p.extraStation !== null && p.stations !== null) {
        // add-on stations are allowed on Team and Business
        extra = (stations - p.stations) * p.extraStation;
        stationOk = true;
      }
      return { plan: p, ok: editorOk && stationOk, total: (p.yearly ?? 0) + extra, extra };
    })
    .filter((c) => c.ok)
    .sort((a, b) => a.total - b.total);
  if (!candidates.length) return null;
  return candidates[0];
}
