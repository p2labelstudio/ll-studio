"use client";

import { useId, useState } from "react";
import Link from "next/link";
import { recommend, plans as defaultPlans, type Plan } from "@/lib/plans";
import { forCurrency, gstNote, money, useCurrency } from "@/lib/currency";

export default function PriceCalc({ plans }: { plans?: Plan[] }) {
  const id = useId();
  const [stations, setStations] = useState(3);
  const [editors, setEditors] = useState(2);

  const { cur } = useCurrency();
  const rec = recommend(stations, editors, forCurrency(plans ?? defaultPlans, cur));
  const extra = stations - (rec?.plan.stations ?? 0);
  const enterprise = !rec || stations > 30 || editors > 10;

  return (
    <section className="calc" aria-labelledby={`${id}-h`}>
      <div className="calc-top">
        <h2 id={`${id}-h`} className="calc-q">
          How many computers and phones have a printer?
        </h2>
        <div className="calc-ctl" data-ui>
          <label htmlFor={`${id}-p`}>
            Print stations <b>{stations}</b>
          </label>
          <input
            id={`${id}-p`}
            type="range"
            min={1}
            max={30}
            value={stations}
            onChange={(e) => setStations(+e.target.value)}
          />
          <div className="calc-step">
            <span id={`${id}-e`}>People who design labels</span>
            <div className="ui-step" role="group" aria-labelledby={`${id}-e`}>
              <button className="ui-btn" aria-label="One fewer editor" onClick={() => setEditors(Math.max(1, editors - 1))}>
                −
              </button>
              <b>{editors}</b>
              <button className="ui-btn" aria-label="One more editor" onClick={() => setEditors(Math.min(15, editors + 1))}>
                +
              </button>
            </div>
          </div>
        </div>
      </div>
      <div className="calc-bottom">
        <p className="calc-fig" aria-live="polite">
          {enterprise ? (
            <span className="fig">Let’s talk</span>
          ) : (
            <>
              <span className="fig">{money(cur, rec!.total)}</span>
              <span className="unit">a month</span>
            </>
          )}
        </p>
        <p className="calc-how">
          {enterprise ? (
            <>
              That is more than the Business plan covers. <Link href="/contact?topic=enterprise">Tell us what you run</Link>.
            </>
          ) : (
            <>
              Cheapest fit: <b>{rec!.plan.name}</b>
              {rec!.extra > 0 ? `, with ${extra} extra station${extra === 1 ? "" : "s"} at ${money(cur, rec!.plan.extraStation ?? 0)} each` : ""}
              . Billed yearly{gstNote(cur)}. Each station prints on any number of printers. Everyone who only prints is free on Team and above.
            </>
          )}
        </p>
      </div>
    </section>
  );
}
