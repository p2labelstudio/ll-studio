import type { Metadata } from "next";
import PageHead from "@/components/PageHead";
import PayCheckout from "@/components/PayCheckout";

export const metadata: Metadata = { title: "Payment", robots: { index: false, follow: false } };

/**
 * The payment provider's default payment link: buyers arrive with ?_ptxn=… and the checkout for
 * that transaction opens here. Plans are chosen in the account site (app.p2label.com).
 */
export default function Pay() {
  return (
    <>
      <PageHead title="Payment." lead="Your secure checkout opens here." color="var(--field-4)" />
      <section className="band">
        <PayCheckout />
      </section>
    </>
  );
}
