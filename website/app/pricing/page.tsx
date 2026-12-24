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
  solo: ["Cloud sync between your PC and phone", "Unlimited templates and the ready-made library", "3 devices instead of 2", "Email support"],
  team: ["Print through other devices", "Unlimited print-only users, free", "Shared template library", "Basic roles and 30 days of print history"],
  business: ["Full roles and permissions", "A year of audit log and print history", "Print API, webhooks, file drop and priority support", "Cheaper extra stations"],
  enterprise: ["Single sign-on", "Custom retention", "A service-level agreement", "Custom roles and onboarding help"],
};

function UpgradePath({ plans }: { plans: Plan[] }) {
  const order = plans;
  const planById = (id: string) => plans.find((p) => p.id === id)!;
  return (
    <ul className="row-list pad bg" style={{ marginTop: 56 }}>
      {order.slice(1).map((next, i) => {
        const prev = order[i];
        const dp = prev.stations !== null && next.stations !== null ? next.stations - prev.stations : null;
        const de = prev.editors !== null && next.editors !== null ? next.editors - prev.editors : null;
        const price = prev.yearly !== null && next.yearly !== null ? next.yearly - prev.yearly : null;
        const priceInr =
          next.inr?.yearly != null ? next.inr.yearly - (prev.inr?.yearly ?? 0) : undefined;
        let honest: React.ReactNode = null;
        if (next.id === "business") {
          const t = planById("team");
          const n = next.stations! - t.stations!;
          honest = (
            <>
              Team with {n} extra stations would cost <Amt usd={t.yearly! + n * t.extraStation!} inr={t.inr ? t.inr.yearly! + n * (t.inr.extraStation ?? 0) : undefined} /> a
              month. Business is <Amt usd={next.yearly!} inr={next.inr?.yearly ?? undefined} /> and brings everything below as well.
            </>
          );
        }
        if (next.id === "team")
          honest = (
            <>
              Solo prints from {prev.stations} computers or phones. Team has {next.stations}, and you can add more at <Amt usd={next.extraStation!} inr={next.inr?.extraStation} /> a month each.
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
                  dp === null ? "unlimited stations" : dp > 0 ? `${dp} more station${dp === 1 ? "" : "s"}` : null,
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
    "Free, Solo, Team, Business and Enterprise. Unlimited printers on every plan, and people who only print are free on Team and up. Every new account gets 14 days of Business.",
};

const baseRows: [string, string, string, string, string, string][] = [
  ["Printers", "Unlimited", "Unlimited", "Unlimited", "Unlimited", "Unlimited"],
  ["Print stations", "2", "2", "5", "10", "Unlimited"],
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
  ["Print API and webhooks", "–", "–", "–", "Yes", "Yes"],
  ["File drop: a file in a folder prints", "–", "–", "–", "Yes", "Yes"],
  ["Live Google Sheets, shop orders and schedules", "–", "–", "–", "Yes", "Yes"],
  ["Single sign-on", "–", "–", "–", "–", "Yes"],
  ["Extra print stations", "–", "–", "$10 a month each", "$6 a month each", "Included"],
  ["Support", "Community", "Email", "Email", "Priority", "Service-level agreement"],
];

export default async function Pricing() {
  const plans = await getPlans();
  const by = (id: string) => plans.find((x) => x.id === id)!;
  const n = (v: number | null) => (v === null ? "Unlimited" : String(v));
  const rows = baseRows.map((r) => {
    if (r[0] === "Print stations") return ["Print stations", ...plans.map((x) => n(x.stations))] as typeof r;
    if (r[0] === "Editors") return ["Editors", ...plans.map((x) => n(x.editors))] as typeof r;
    if (r[0] === "Extra print stations")
      return [
        "Extra print stations",
        "–",
        "–",
        <><Amt usd={by("team").extraStation!} inr={by("team").inr?.extraStation} /> a month each</>,
        <><Amt usd={by("business").extraStation!} inr={by("business").inr?.extraStation} /> a month each</>,
        "Included",
      ] as unknown as typeof r;
    return r;
  });
  return (
    <>
      <PageHead
        title="Unlimited printers on every plan."
        lead={
          BILLING_OPEN
            ? "You pay for the computers and phones that print, and the people who design labels. Everyone who only presses Print is free on Team and up."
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
          Prices are in US dollars, or Indian rupees for customers in India (GST is added on top), and billed yearly unless you choose monthly. Other taxes are added at checkout where they apply. A
          print station is a computer or phone with printers of its own. It uses as many as you connect, and a phone that prints through another
          device is not one. The Print API and file drop are explained in the <Link href="/docs/automation">docs</Link>.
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

      <section className="band" aria-labelledby="pr-up">
        <h2 id="pr-up" className="h2" data-rv>
          Why the next plan is better
        </h2>
        <p className="muted" style={{ marginTop: 16 }} data-rv>
          Prices are per month, billed yearly.
        </p>
        <UpgradePath plans={plans} />
      </section>

      <section className="band" aria-labelledby="pr-usage">
        <h2 id="pr-usage" className="h2" data-rv>
          See your usage in the app
        </h2>
        <div className="cols">
          <div className="col-a body" data-rv>
            <p>
              Your plan, which computers and phones print on it, your printers and your editors, on a single screen. A print station counts once
              it prints and stops counting after 30 days unused.
            </p>
            <p>
              Replacing a computer? Remove the old one from your plan and the new one takes its place.
            </p>
          </div>
          <div className="col-b" data-rv>
            <Shot name="pc-plan" alt="The Plan and usage screen showing print stations 2 of 10, editors 2 of 10 and what the plan includes" />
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
