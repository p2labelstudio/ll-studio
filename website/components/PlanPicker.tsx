"use client";

import Link from "next/link";
import { useState } from "react";
import { plans as defaultPlans, TRIAL_DAYS, TRIAL_PLAN, type Plan } from "@/lib/plans";
import { BILLING_OPEN } from "@/lib/site";
import { CurrencyNote, forCurrency, gstNote, money, useCurrency, type Cur } from "@/lib/currency";

function Price({ plan, yearly, cur }: { plan: Plan; yearly: boolean; cur: Cur }) {
  if (plan.yearly === null) {
    return (
      <>
        <span className="fig">Custom</span>
        <span className="per">from about {money(cur, plan.from ?? 250)} a month</span>
      </>
    );
  }
  const v = yearly ? plan.yearly : plan.monthly;
  return (
    <>
      <span className="fig">{money(cur, v ?? 0)}</span>
      <span className="per">
        a month{plan.yearly === 0 ? ", always" : yearly ? `, billed yearly: ${money(cur, plan.yearlyTotal ?? plan.yearly * 10)} a year, 2 months free` : ", billed monthly"}{plan.yearly ? gstNote(cur) : ""}
      </span>
    </>
  );
}

export default function PlanPicker({ initial = "team", compareHref = "/pricing#compare", plans: rawPlans = defaultPlans }: { initial?: Plan["id"]; compareHref?: string; plans?: Plan[] }) {
  const [sel, setSel] = useState<Plan["id"]>(initial);
  const [yearly, setYearly] = useState(true);
  const { cur } = useCurrency();
  const plans = forCurrency(rawPlans, cur);
  const plan = plans.find((p) => p.id === sel)!;

  return (
    <div className="picker">
      <div className="picker-names">
        <div className="bill" role="group" aria-label="Billing period">
          <button aria-pressed={yearly} className={yearly ? "on" : ""} onClick={() => setYearly(true)}>
            Yearly · 2 months free
          </button>
          <button aria-pressed={!yearly} className={!yearly ? "on" : ""} onClick={() => setYearly(false)}>
            Monthly
          </button>
        </div>
        <CurrencyNote />
        <div role="tablist" aria-label="Plans" className="names">
          {plans.map((p) => (
            <button
              key={p.id}
              role="tab"
              id={`plan-${p.id}`}
              aria-selected={p.id === sel}
              aria-controls="plan-stage"
              className={p.id === sel ? "on" : ""}
              onClick={() => setSel(p.id)}
            >
              {p.name}
            </button>
          ))}
        </div>
      </div>

      <div className="picker-stage" id="plan-stage" role="tabpanel" aria-labelledby={`plan-${plan.id}`}>
        <div className="stage-swap" key={plan.id + yearly}>
          <p className="price">
            <Price plan={plan} yearly={yearly} cur={cur} />
          </p>
          {!BILLING_OPEN && plan.id !== "free" && plan.id !== "enterprise" && (
            <p className="buy-soon">
              <span className="status soon">Coming soon</span> This plan can&rsquo;t be bought yet.
            </p>
          )}
          <p className="who">{plan.who}</p>
          <p className="blurb">{plan.blurb}</p>
          <ul className="incl">
            {plan.includes.map((x) => (
              <li key={x}>{x}</li>
            ))}
          </ul>
          {plan.id === "enterprise" ? (
            <Link href="/contact?topic=enterprise" className="btn" data-track="cta_click" data-track-props={JSON.stringify({ label: "plan", plan: plan.id, location: "pricing" })}>
              Talk to us
            </Link>
          ) : plan.id === "business" ? (
            <Link href="/download" className="btn" data-track="cta_click" data-track-props={JSON.stringify({ label: "plan", plan: plan.id, location: "pricing" })}>
              Start the {TRIAL_DAYS}-day trial
            </Link>
          ) : (
            <Link href="/download" className="btn" data-track="cta_click" data-track-props={JSON.stringify({ label: "plan", plan: plan.id, location: "pricing" })}>
              {BILLING_OPEN || plan.id === "free" ? plan.cta : "Try it free"}
            </Link>
          )}
          <a href={compareHref} className="link" style={{ display: "inline-block", marginTop: 18, marginLeft: 20 }}>
            Compare every plan
          </a>
          {plan.id !== "business" && plan.id !== "enterprise" && (
            <p className="trial-note">
              Every new account starts with {TRIAL_DAYS} days of {TRIAL_PLAN}, no card. Afterwards it falls back to Free
              unless you pick a plan.
            </p>
          )}
        </div>
      </div>
    </div>
  );
}
