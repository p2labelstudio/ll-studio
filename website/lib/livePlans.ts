import { plans as fallback, type Plan } from "./plans";

// The plans service (LL Studio Cloud's HTTP address); without it the built-in numbers are shown.
const API = process.env.NEXT_PUBLIC_API_URL ?? "https://api.p2label.com";

type Live = {
  plans: {
    id: string;
    price: {
      monthly: number | null;
      yearly: number | null;
      yearlyPerMonth: number | null;
      from?: number;
      inr?: { monthly: number | null; yearly: number | null; yearlyPerMonth: number | null; from?: number };
    };
    limits: { printers: number | null; editors: number | null };
    addons: { printer?: number; editor?: number; inr?: { printer?: number; editor?: number } };
  }[];
};

/** Plan catalogue from the live backend; copy stays local, numbers come from the server. Falls back to the built-in numbers. */
export async function getPlans(): Promise<Plan[]> {
  if (!API) return fallback;
  try {
    const r = await fetch(`${API}/plans`, { next: { revalidate: 600 } });
    if (!r.ok) return fallback;
    const live = (await r.json()) as Live;
    return fallback.map((p) => {
      const l = live.plans.find((x) => x.id === p.id);
      if (!l) return p;
      return {
        ...p,
        yearly: l.price.yearlyPerMonth ?? p.yearly,
        monthly: l.price.monthly ?? p.monthly,
        printers: l.limits.printers,
        editors: l.limits.editors,
        extraPrinter: l.addons.printer ?? null,
        extraEditor: l.addons.editor ?? null,
        yearlyTotal: l.price.yearly ?? undefined,
        from: l.price.from,
        inr: l.price.inr
          ? {
              yearly: l.price.inr.yearlyPerMonth,
              monthly: l.price.inr.monthly,
              yearlyTotal: l.price.inr.yearly ?? undefined,
              extraPrinter: l.addons.inr?.printer,
              extraEditor: l.addons.inr?.editor,
              from: l.price.inr.from,
            }
          : p.inr,
      };
    });
  } catch {
    return fallback;
  }
}
