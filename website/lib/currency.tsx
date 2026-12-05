"use client";

import { createContext, useContext, useEffect, useState, type ReactNode } from "react";
import type { Plan } from "./plans";

export type Cur = "USD" | "INR";
const KEY = "ll-currency";
const Ctx = createContext<{ cur: Cur; setCur: (c: Cur) => void; ready: boolean }>({ cur: "USD", setCur: () => {}, ready: false });

export const useCurrency = () => useContext(Ctx);

/** Defaults to INR for visitors in India, USD elsewhere. A manual choice is remembered. */
export function CurrencyProvider({ children }: { children: ReactNode }) {
  const [cur, set] = useState<Cur>("USD");
  const [ready, setReady] = useState(false);
  useEffect(() => {
    let saved: string | null = null;
    try {
      saved = localStorage.getItem(KEY);
    } catch {}
    if (saved === "USD" || saved === "INR") {
      set(saved);
      return setReady(true);
    }
    fetch("/api/geo")
      .then((r) => r.json())
      .then((j: { country?: string }) => j.country === "IN" && set("INR"))
      .catch(() => {})
      .finally(() => setReady(true));
  }, []);
  const setCur = (c: Cur) => {
    set(c);
    try {
      localStorage.setItem(KEY, c);
    } catch {}
  };
  return <Ctx.Provider value={{ cur, setCur, ready }}>{children}</Ctx.Provider>;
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

export function CurrencySwitch() {
  const { cur, setCur } = useCurrency();
  return (
    <div className="bill" role="group" aria-label="Currency">
      {(["USD", "INR"] as Cur[]).map((c) => (
        <button key={c} className={cur === c ? "on" : ""} aria-pressed={cur === c} onClick={() => setCur(c)}>
          {sym(c)} {c}
        </button>
      ))}
    </div>
  );
}

/** An amount shown in the visitor's currency. */
export function Amt({ usd, inr }: { usd: number; inr?: number }) {
  const { cur } = useCurrency();
  return <>{money(cur, cur === "INR" && inr !== undefined ? inr : usd)}</>;
}
