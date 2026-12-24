import type { Metadata } from "next";
import Link from "next/link";
import PageHead from "@/components/PageHead";
import CtaBand from "@/components/CtaBand";
import Shot from "@/components/Shot";

export const metadata: Metadata = {
  title: "For organisations",
  description:
    "Labels across many sites and printers, managed once: roles, audit history, API access, single sign-on and a service-level agreement.",
};

export default function Enterprise() {
  return (
    <>
      <PageHead
        title="Every site, managed once."
        lead="One organisation, many printers and people, and a clear record of who printed what, from which device."
        color="var(--field-5)"
      >
        <Link href="/contact?topic=enterprise" className="btn">
          Talk to us
        </Link>
        <Link href="/download" className="btn btn-ghost">
          Try Business free for 14 days
        </Link>
      </PageHead>

      <section className="band" aria-labelledby="en-h">
        <h2 id="en-h" className="h2" data-rv>
          Built for teams that share printers
        </h2>
        <div className="cols">
          <div className="col-a" data-rv>
            <Shot name="pc-team" alt="The Team screen with people, roles and editor seats" />
          </div>
          <div className="col-b">
            <ul className="row-list">
              <li data-rv>
                <h3>Roles that fit</h3>
                <p>Owner, admin, editor and print-only. Editors design labels, everyone else prints them, and print-only users are always free.</p>
              </li>
              <li data-rv>
                <h3>A record of every print</h3>
                <p>Who printed what, on which printer, from which device. Exportable. One year of history on Business, longer on Enterprise.</p>
              </li>
              <li data-rv>
                <h3>Shared libraries</h3>
                <p>One template library for the whole organisation, so every site prints the same label.</p>
              </li>
              <li data-rv>
                <h3>Print across sites</h3>
                <p>Send a job from head office to a printer in any branch that is signed in to your organisation.</p>
              </li>
            </ul>
          </div>
        </div>
      </section>

      <section className="band on-field" style={{ background: "var(--field-1)" }} aria-labelledby="en-e">
        <h2 id="en-e" className="h2" data-rv>
          What Enterprise adds
        </h2>
        <ul className="row-list" style={{ marginTop: 40 }}>
          <li data-rv>
            <h3>Single sign-on</h3>
            <p>Use your identity provider instead of separate passwords.</p>
          </li>
          <li data-rv>
            <h3>API access</h3>
            <p>Trigger prints and manage templates from your own systems.</p>
          </li>
          <li data-rv>
            <h3>Custom retention</h3>
            <p>Keep print history for as long as your policy says.</p>
          </li>
          <li data-rv>
            <h3>Service-level agreement</h3>
            <p>Agreed response times, and a person who knows your account.</p>
          </li>
          <li data-rv>
            <h3>Unlimited print stations, printers and editors</h3>
            <p>Priced to your size, from about $250 a month.</p>
          </li>
        </ul>
      </section>

      <section className="band" aria-labelledby="en-s">
        <h2 id="en-s" className="h2" data-rv>
          Ask us the hard questions
        </h2>
        <p className="lead" style={{ marginTop: 32 }} data-rv>
          The{" "}
          <Link href="/security" className="link">
            security page
          </Link>{" "}
          says what is protected today and what is not, including end-to-end encryption.
        </p>
      </section>

      <CtaBand word="Talk" href="/contact?topic=enterprise" line="Tell us about your sites and printers. A person replies." />
    </>
  );
}
