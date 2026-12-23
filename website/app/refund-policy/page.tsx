import type { Metadata } from "next";
import Link from "next/link";
import PageHead from "@/components/PageHead";

export const metadata: Metadata = {
  title: "Refund policy",
  description:
    "Refunds for LL Studio plans: a full refund within 14 days of any payment, how to ask for one, and how long it takes.",
};

export default function RefundPolicy() {
  return (
    <>
      <PageHead title="Refund policy." lead="Effective 7 December 2026. Plain words." color="var(--field-3)" />
      <section className="band">
        <div className="prose">
          <h2>The short version</h2>
          <p>
            If LL Studio isn&rsquo;t right for you, ask within <b>14 days of a payment</b> and we refund that payment in full. This applies to the
            first payment and to every renewal, monthly or yearly. You don&rsquo;t need to give a reason.
          </p>

          <h2>Try it before you pay</h2>
          <p>
            Every new account gets 14 days of the Business plan without a card, and the Free plan has no time limit. Nothing is charged for
            either, so there is nothing to refund. We would rather you try LL Studio with your own printer and labels before you buy.
          </p>

          <h2>Within 14 days of a payment</h2>
          <ul>
            <li>We refund the whole payment, including any tax charged with it.</li>
            <li>The plan ends when the refund is made, and the account moves to the Free plan. Your labels, templates and data stay; anything beyond the Free plan&rsquo;s limits becomes read-only, never deleted.</li>
            <li>This covers plan payments and extra print stations or editors paid for in the same payment.</li>
          </ul>

          <h2>After 14 days</h2>
          <p>
            You can cancel at any time, in the app or on your account page. The plan stays active until the end of the period you paid for and
            then does not renew. We don&rsquo;t refund the unused part of a month or year after the 14 days, and moving to a smaller plan or removing
            extra print stations or editors takes effect from your next payment.
          </p>

          <h2>Always refunded</h2>
          <p>Whenever it happened, we refund in full:</p>
          <ul>
            <li>a payment charged by mistake, or charged twice;</li>
            <li>a renewal after you had already cancelled;</li>
            <li>a period in which LL Studio Cloud did not work for you because of a fault on our side that we could not fix.</li>
          </ul>

          <h2>How to ask</h2>
          <p>
            Write to <a href="mailto:hello@p2label.com?subject=Refund%20request">hello@p2label.com</a> or use the{" "}
            <Link href="/contact?topic=billing">contact form</Link> with the email address of your account and the date of the payment. A person
            reads every request and replies within two working days.
          </p>
          <p>
            Payments in US dollars are handled by Paddle, our merchant of record, so you can also ask for a refund through the link in your Paddle
            receipt. Payments in Indian rupees go through Razorpay and are refunded by us.
          </p>

          <h2>How long it takes</h2>
          <p>
            Refunds go back to the card or account you paid with. Once we approve one, it usually shows on your statement within 5 to 10 working
            days, depending on your bank.
          </p>

          <h2>Before a chargeback</h2>
          <p>
            Please write to us first. A refund is usually faster than a chargeback, and we will sort out any wrong charge.
          </p>

          <h2>Enterprise</h2>
          <p>Enterprise plans with a signed agreement follow the refund terms in that agreement.</p>

          <h2>Your rights</h2>
          <p>
            This policy adds to your rights under consumer law where you live, including the Consumer Protection Act in India and the right to
            cancel in the EU and UK. It never takes them away. It is part of our <Link href="/terms">terms</Link>.
          </p>
        </div>
      </section>
    </>
  );
}
