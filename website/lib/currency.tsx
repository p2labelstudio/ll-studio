"use client";

import { createContext, useContext, useEffect, useState, type ReactNode } from "react";
import type { Plan } from "./plans";

export type Cur = "USD" | "INR";
const Ctx = createContext<{ cur: Cur; ready: boolean }>({ cur: "USD", ready: false });

export const useCurrency = () => useContext(Ctx);

/** Rupee prices for India once rupee payments are set up (NEXT_PUBLIC_RUPEE_PRICES=true); until then India sees and pays the checkout's prices like everyone else. */
const RUPEES = process.env.NEXT_PUBLIC_RUPEE_PRICES === "true";

/**
 * The currency comes from where the visitor is, not from a choice: rupees in India, US dollars
 * elsewhere (checkout then charges in the buyer's local currency). The server decides the same way at checkout, from the same IP country.
 */
export function CurrencyProvider({ children }: { children: ReactNode }) {
  const [cur, set] = useState<Cur>("USD");
  const [ready, setReady] = useState(false);
  useEffect(() => {
    fetch("/api/geo")
      .then((r) => r.json())
      .then((j: { country?: string }) => RUPEES && j.country === "IN" && set("INR"))
      .catch(() => set("USD")) // Unknown location: US dollars, as for the rest of the world.
      .finally(() => setReady(true));
  }, []);
  return <Ctx.Provider value={{ cur, ready }}>{children}</Ctx.Provider>;
}

export const sym = (c: Cur) => (c === "INR" ? "₹" : "$");
export const money = (c: Cur, n: number) => `${sym(c)}${n.toLocaleString(c === "INR" ? "en-IN" : "en-US")}`;
export const gstNote = (c: Cur) => (c === "INR" ? " + GST" : "");

/** The plan list priced in the chosen currency (same shape, so components stay the same). */
export function forCurrency(list: Plan[], c: Cur): Plan[] {
  return list.map((p) => {
    const base = { ...p, yearlyTotal: p.yearlyTotal ?? (p.yearly === null ? undefined : p.yearly * 10) };
    if (c === "USD" || !p.inr) return base;
    return {
      ...base,
      yearly: p.inr.yearly,
      monthly: p.inr.monthly,
      yearlyTotal: p.inr.yearlyTotal,
      extraPrinter: p.inr.extraPrinter ?? null,
      extraEditor: p.inr.extraEditor ?? null,
      from: p.inr.from,
    };
  });
}

/** How this visitor will pay, in place of a currency switch. */
export function CurrencyNote() {
  const { cur } = useCurrency();
  return (
    <p className="cur-note">
      {cur === "INR"
        ? "Prices in Indian rupees for India, GST added. Pay by UPI, card or net banking."
        : "Prices in US dollars. Checkout charges in your local currency, with any tax shown there."}
    </p>
  );
}

/** An amount shown in the visitor's currency. */
export function Amt({ usd, inr }: { usd: number; inr?: number }) {
  const { cur } = useCurrency();
  return <>{money(cur, cur === "INR" && inr !== undefined ? inr : usd)}</>;
}
