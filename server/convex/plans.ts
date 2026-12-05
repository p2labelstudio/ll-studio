// What the community edition allows. A self-hosted server has one edition with no limits:
// everything one person or a small team needs, on hardware you run. The apps read it
// through `plan:status` exactly like a plan from LL Studio Cloud, so they need no
// special case for it.

export type PlanId = "community";
export type Role = "owner" | "admin" | "editor" | "print";

export interface Plan {
  id: PlanId;
  name: string;
  tagline: string;
  limits: {
    /** null is unlimited. */
    printers: number | null;
    editors: number | null;
    devices: number | null;
    templates: number | null;
    /** Days of print history kept on the server (the community edition keeps none). */
    historyDays: number;
  };
  features: {
    sync: boolean;
    catalog: boolean;
    dataPrinting: "basic" | "full";
    remotePrinting: boolean;
    printOnlyUsers: boolean;
    roles: "none" | "basic" | "full";
    sharedLibrary: boolean;
    audit: boolean;
    api: boolean;
    sso: boolean;
    sla: boolean;
  };
  highlights: string[];
}

/** Clients keep working on their cached plan for this long without reaching the server. */
export const OFFLINE_GRACE_DAYS = 14;
/** A printer stops being listed as in use after this long without printing. */
export const PRINTER_IDLE_DAYS = 30;

export const COMMUNITY: Plan = {
  id: "community",
  name: "Community",
  tagline: "Self-hosted, no limits",
  limits: { printers: null, editors: null, devices: null, templates: null, historyDays: 0 },
  features: {
    sync: true,
    catalog: true,
    dataPrinting: "basic",
    remotePrinting: true,
    printOnlyUsers: false,
    roles: "basic",
    sharedLibrary: true,
    audit: false,
    api: false,
    sso: false,
    sla: false,
  },
  highlights: [
    "Unlimited printers, devices and labels",
    "Sync between your PCs and phones",
    "Print through your other devices",
    "One team with a shared library",
  ],
};

export const PLANS: Plan[] = [COMMUNITY];

export function plan(_id?: string): Plan {
  return COMMUNITY;
}

/** Everyone who designs labels. The community edition has owners and editors. */
export const EDITOR_ROLES: Role[] = ["owner", "admin", "editor"];
export const ROLES: Role[] = ["owner", "editor"];

export const CAN = {
  design: (r: Role) => r !== "print",
  manageMembers: (r: Role) => r === "owner" || r === "admin",
  billing: (_r: Role) => false,
  audit: (_r: Role) => false,
  sharedLibraryWrite: (r: Role) => r !== "print",
};

/** What GET /plans answers on a self-hosted server. */
export function catalogue() {
  return {
    edition: "community",
    offlineGraceDays: OFFLINE_GRACE_DAYS,
    printerIdleDays: PRINTER_IDLE_DAYS,
    plans: PLANS,
  };
}
