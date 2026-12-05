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
  printers: number | null; // null = unlimited
  editors: number | null;
  extraPrinter: number | null; // per month
  extraEditor?: number | null; // per month
  yearlyTotal?: number; // per year
  from?: number; // enterprise "from" price per month
  inr?: { yearly: number | null; monthly: number | null; yearlyTotal?: number; extraPrinter?: number; extraEditor?: number; from?: number };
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
    who: "Try it on one printer",
    printers: 1,
    editors: 1,
    extraPrinter: null,
    blurb:
      "One printer, one editor and three templates. Design and print on your PC or phone. No account sync, no printing through other devices.",
    includes: ["1 printer", "1 editor", "2 devices", "3 templates", "Community support"],
    cta: "Start free",
  },
  {
    id: "solo",
    inr: { yearly: 399, monthly: 499, yearlyTotal: 4788 },
    name: "Solo",
    yearly: 9,
    monthly: 12,
    who: "One owner, a couple of printers",
    printers: 2,
    editors: 1,
    extraPrinter: null,
    blurb:
      "Everything a one-person business needs: unlimited templates, the ready-made template library, cloud sync between your PC and phone, and basic data-linked printing from a spreadsheet.",
    includes: [
      "2 printers",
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
    inr: { yearly: 1499, monthly: 1799, yearlyTotal: 17988, extraPrinter: 199, extraEditor: 399 },
    name: "Team",
    yearly: 29,
    monthly: 35,
    who: "A small shop or workshop",
    printers: 5,
    editors: 3,
    extraPrinter: 4,
    blurb:
      "Print from any device to any printer in the building. Three editors design the labels, and everyone else on the team prints them for free.",
    includes: [
      "5 printers",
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
    inr: { yearly: 3999, monthly: 4799, yearlyTotal: 47988, extraPrinter: 149, extraEditor: 299 },
    name: "Business",
    yearly: 79,
    monthly: 95,
    who: "Several sites, many printers",
    printers: 15,
    editors: 10,
    extraPrinter: 3,
    blurb:
      "Full roles and permissions, a year of print history and audit trail, and API access. This is the plan every new account gets for its 14-day trial.",
    includes: [
      "15 printers",
      "10 editors",
      "Unlimited print-only users",
      "Unlimited devices",
      "Full roles and permissions",
      "1 year of audit log and print history",
      "API access",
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
    printers: null,
    editors: null,
    extraPrinter: null,
    blurb:
      "Unlimited printers and editors, single sign-on, API, a service-level agreement and the data retention your policy asks for. Priced to your size, from about $250 a month.",
    includes: [
      "Unlimited printers and editors",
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

/** Cheapest plan that fits the given printers and editors, with any printer add-ons. */
export function recommend(printers: number, editors: number, list: Plan[] = plans) {
  const candidates = list
    .filter((p) => p.yearly !== null && p.id !== "enterprise")
    .map((p) => {
      const editorOk = p.editors === null || editors <= p.editors;
      let extra = 0;
      let printerOk = p.printers === null || printers <= p.printers;
      if (!printerOk && p.extraPrinter !== null && p.printers !== null) {
        // add-on printers are allowed on Team and Business
        extra = (printers - p.printers) * p.extraPrinter;
        printerOk = true;
      }
      return { plan: p, ok: editorOk && printerOk, total: (p.yearly ?? 0) + extra, extra };
    })
    .filter((c) => c.ok)
    .sort((a, b) => a.total - b.total);
  if (!candidates.length) return null;
  return candidates[0];
}
