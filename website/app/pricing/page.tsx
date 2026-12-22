import type { Metadata } from "next";
import Link from "next/link";
import { BILLING_OPEN } from "@/lib/site";
import PageHead from "@/components/PageHead";
import PlanPicker from "@/components/PlanPicker";
import PriceCalc from "@/components/PriceCalc";
import FaqCards from "@/components/FaqCards";
import CtaBand from "@/components/CtaBand";
import { pricingFaq } from "@/lib/faq";
import { getPlans } from "@/lib/livePlans";
import type { Plan } from "@/lib/plans";
import { Amt } from "@/lib/currency";
import Shot from "@/components/Shot";

const gained: Record<string, string[]> = {
  solo: ["Cloud sync between your PC and phone", "Unlimited templates and the ready-made library", "Spreadsheet printing", "Email support"],
  team: ["Print through other devices", "Unlimited print-only users, free", "Shared template library", "Basic roles and 30 days of print history"],
  business: ["Full roles and permissions", "A year of audit log and print history", "API access and priority support", "Cheaper extra printers"],
  enterprise: ["Single sign-on", "Custom retention", "A service-level agreement", "Unlimited printers and editors"],
};

function UpgradePath({ plans }: { plans: Plan[] }) {
  const order = plans;
  const planById = (id: string) => plans.find((p) => p.id === id)!;
  return (
    <ul className="row-list pad bg" style={{ marginTop: 56 }}>
      {order.slice(1).map((next, i) => {
        const prev = order[i];
        const dp = prev.printers !== null && next.printers !== null ? next.printers - prev.printers : null;
        const de = prev.editors !== null && next.editors !== null ? next.editors - prev.editors : null;
        const price = prev.yearly !== null && next.yearly !== null ? next.yearly - prev.yearly : null;
        const priceInr =
          next.inr?.yearly != null ? next.inr.yearly - (prev.inr?.yearly ?? 0) : undefined;
        let honest: React.ReactNode = null;
        if (next.id === "business") {
          const t = planById("team");
          const n = next.printers! - t.printers!;
          honest = (
            <>
              Team with {n} extra printers would cost <Amt usd={t.yearly! + n * t.extraPrinter!} inr={t.inr ? t.inr.yearly! + n * (t.inr.extraPrinter ?? 0) : undefined} /> a
              month. Business is <Amt usd={next.yearly!} inr={next.inr?.yearly ?? undefined} /> and adds {de} more editors, full roles, a year of history and API access.
            </>
          );
        }
        if (next.id === "team")
          honest = (
            <>
              Solo cannot add printers. Team goes up to 5, and you can add more at <Amt usd={next.extraPrinter!} inr={next.inr?.extraPrinter} /> each.
            </>
          );
        return (
          <li key={next.id} data-rv>
            <h3>
              {prev.name} to {next.name}
            </h3>
            <div>
              <p>
                {price !== null ? (
                  <>
                    +<Amt usd={price} inr={priceInr} /> a month
                  </>
                ) : (
                  "Custom price"
                )}
                {[
                  dp === null ? "unlimited printers" : `${dp} more printer${dp === 1 ? "" : "s"}`,
                  de === null ? "unlimited editors" : de > 0 ? `${de} more editor${de === 1 ? "" : "s"}` : null,
                ]
                  .filter(Boolean)
                  .map((x) => `, ${x}`)
                  .join("")}
                .
              </p>
              {honest && <p className="muted" style={{ marginTop: 8 }}>{honest}</p>}
              <ul className="dotlist" style={{ marginTop: 14 }}>
                {(gained[next.id] ?? []).map((g) => (
                  <li key={g}>{g}</li>
                ))}
              </ul>
            </div>
          </li>
        );
      })}
    </ul>
  );
}

export const metadata: Metadata = {
  title: "Pricing: free label printing software and paid plans",
  description:
    "Free, Solo, Team, Business and Enterprise. Priced by printers and editors, not by every person who presses Print. Every new account gets 14 days of Business.",
};

const baseRows: [string, string, string, string, string, string][] = [
  ["Printers", "1", "2", "5", "15", "Unlimited"],
  ["Editors", "1", "1", "3", "10", "Unlimited"],
  ["Print-only users", "–", "–", "Unlimited", "Unlimited", "Unlimited"],
  ["Devices", "2", "3", "Unlimited (fair use)", "Unlimited", "Unlimited"],
  ["Templates", "3", "Unlimited", "Unlimited", "Unlimited", "Unlimited"],
  ["Ready-made template library", "–", "Yes", "Yes", "Yes", "Yes"],
  ["Cloud sync", "–", "Yes", "Yes", "Yes", "Yes"],
  ["Print through other devices", "–", "–", "Yes", "Yes", "Yes"],
  ["Shared template library", "–", "–", "Yes", "Yes", "Yes"],
  ["Spreadsheet and database printing", "Basic", "Basic", "Yes", "Yes", "Yes"],
  ["Roles and permissions", "–", "–", "Basic", "Full", "Full and custom"],
  ["Print history and audit log", "–", "–", "30 days", "1 year", "Custom"],
  ["API access", "–", "–", "–", "Yes", "Yes"],
  ["Single sign-on", "–", "–", "–", "–", "Yes"],
  ["Extra printers", "–", "–", "$4 a month each", "$3 a month each", "Included"],
  ["Support", "Community", "Email", "Email", "Priority", "Service-level agreement"],
];

export default async function Pricing() {
  const plans = await getPlans();
  const by = (id: string) => plans.find((x) => x.id === id)!;
  const n = (v: number | null) => (v === null ? "Unlimited" : String(v));
  const rows = baseRows.map((r) => {
    if (r[0] === "Printers") return ["Printers", ...plans.map((x) => n(x.printers))] as typeof r;
    if (r[0] === "Editors") return ["Editors", ...plans.map((x) => n(x.editors))] as typeof r;
    if (r[0] === "Extra printers")
      return [
        "Extra printers",
        "–",
        "–",
        <><Amt usd={by("team").extraPrinter!} inr={by("team").inr?.extraPrinter} /> a month each</>,
        <><Amt usd={by("business").extraPrinter!} inr={by("business").inr?.extraPrinter} /> a month each</>,
        "Included",
      ] as unknown as typeof r;
    return r;
  });
  return (
    <>
      <PageHead
        title="Plans for one printer or a hundred."
        lead={
          BILLING_OPEN
            ? "You pay for printers and the people who design labels. Everyone who only presses Print is free."
            : "Paid plans are coming soon and can't be bought yet. These are the prices we plan to launch with. Until then, LL Studio is free to use."
        }
        color="var(--field-3)"
        compact
      >
        <a href="#compare" className="btn">
          Compare every plan
        </a>
      </PageHead>

      <section aria-labelledby="pr-plans">
        <h2 id="pr-plans" className="sr-only">
          Plans
        </h2>
        <PlanPicker initial="solo" compareHref="#compare" plans={plans} />
      </section>

      <PriceCalc plans={plans} />

      <section className="band" id="compare" aria-labelledby="pr-table">
        <h2 id="pr-table" className="h2" data-rv>
          Compare every plan
        </h2>
        <div className="tablewrap" data-rv>
          <table className="compare">
            <thead>
              <tr>
                <th scope="col">
                  <span className="sr-only">Feature</span>
                </th>
                <th scope="col">Free</th>
                <th scope="col">Solo</th>
                <th scope="col">Team</th>
                <th scope="col">Business</th>
                <th scope="col">Enterprise</th>
              </tr>
            </thead>
            <tbody>
              {rows.map(([name, ...vals]) => (
                <tr key={name}>
                  <th scope="row">{name}</th>
                  {vals.map((v, i) => (
                    <td key={i} className={v === "–" ? "n" : v === "Yes" ? "y" : undefined}>
                      {v}
                    </td>
                  ))}
                </tr>
              ))}
            </tbody>
          </table>
        </div>
        <p className="muted body" style={{ marginTop: 24 }}>
          Prices are in US dollars, or Indian rupees for customers in India (GST is added on top), and billed yearly unless you choose monthly. Other taxes are added at checkout where they apply. Some Business
          and Enterprise features, such as API access and single sign-on, are rolling out as plans launch.
        </p>
      </section>

      <section className="band" aria-labelledby="pr-own" style={{ background: "var(--surface)" }}>
        <h2 id="pr-own" className="h2" data-rv>
          Or run it yourself, free
        </h2>
        <div className="cols">
          <div className="col-a body" data-rv>
            <p>
              The community edition is open source. Put the server on a PC, NAS or Raspberry Pi you own: sync, print through your
              other devices and a shared library, with no limits on printers or devices.
            </p>
          </div>
          <div className="col-b" data-rv>
            <p>
              <Link href="/self-host" className="btn">
                Run your own server
              </Link>
            </p>
          </div>
        </div>
      </section>

      {/* <section className="band" aria-labelledby="pr-up" style={{ background: "var(--surface)" }}>
        <h2 id="pr-up" className="h2" data-rv>
          Why the next plan is better
        </h2>
        <UpgradePath plans={plans} />
      </section> */}

      <section className="band" aria-labelledby="pr-usage">
        <h2 id="pr-usage" className="h2" data-rv>
          See your usage in the app
        </h2>
        <div className="cols">
          <div className="col-a body" data-rv>
            <p>
              Your plan, how many printers and editors you use, and when each printer last printed, on a single screen. A printer counts once it
              prints and stops counting after 30 days unused.
            </p>
            <p>
              Replacing one? Remove the old printer from your plan and the new one takes its place.
            </p>
          </div>
          <div className="col-b" data-rv>
            <Shot name="pc-plan" alt="The Plan and usage screen showing printers 3 of 15, editors 2 of 10 and what the plan includes" />
          </div>
        </div>
      </section>

      <section className="faq" aria-labelledby="pr-faq">
        <h2 id="pr-faq" className="h2" data-rv>
          Pricing questions
        </h2>
        <FaqCards items={pricingFaq} id="pr-faq-cards" />
      </section>

      <CtaBand line="Every new account gets 14 days of Business. No card needed." />
    </>
  );
}
