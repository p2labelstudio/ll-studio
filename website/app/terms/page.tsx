import type { Metadata } from "next";
import PageHead from "@/components/PageHead";

export const metadata: Metadata = {
  title: "Terms",
  description: "The terms for using LL Studio Cloud, its plans and the official LL Studio apps.",
};

export default function Terms() {
  return (
    <>
      <PageHead title="Terms." lead="Effective 4 December 2026." color="var(--field-4)" />
      <section className="band">
        <div className="prose">
          <h2>1. These terms</h2>
          <p>
            These terms are an agreement between you and the owners of LL Studio, Suvam Sinha and Akash Paul of Kolkata, India (&ldquo;we&rdquo;), for LL Studio Cloud (accounts, sync, printing
            through other devices, team and automation features at p2label.com) and the official LL Studio apps. If you accept them for a company,
            you confirm you may bind it, and &ldquo;you&rdquo; means the company. The community edition&rsquo;s source code is licensed separately
            under the GNU Affero General Public License v3; these terms do not limit that licence.
          </p>

          <h2>2. Your account</h2>
          <p>
            Give a working email address, keep your password to yourself and tell us if you think someone else is using your account. You are
            responsible for what happens in it. You must be 18 or older.
          </p>

          <h2>3. Plans, trial and payment</h2>
          <ul>
            <li>New accounts get a 14-day trial of the Business plan without a card. After it, the account moves to the Free plan unless you choose a paid one.</li>
            <li>
              Paid plans are billed in advance each month or year and renew until you cancel. You can cancel any time; the plan stays until the end
              of the period you paid for. Payments in US dollars are handled by Paddle as the merchant of record, under its own terms; payments in
              Indian rupees by Razorpay. Prices include or add taxes as shown at checkout.
            </li>
            <li>
              If you were charged in error, or a refund is due under the law or the payment provider&rsquo;s terms, write to us and we will arrange it. Our{" "}
              <a href="/refund-policy">refund policy</a> gives a full refund within 14 days of any payment.
            </li>
            <li>We may change prices for future periods; we will tell you at least 30 days before a change applies to your plan.</li>
            <li>
              A plan sets how many print stations it covers: computers and phones that print on printers of their own. Each may use any number
              of printers. Subscriptions from before December 2026 counted printers; they may use whichever of the two rules allows more.
            </li>
            <li>
              When an account is over a plan&rsquo;s limits (after a downgrade, for example), nothing is deleted: the extra print stations, members or
              items are locked or read-only until you are within the limits again.
            </li>
          </ul>

          <h2>4. Your content</h2>
          <p>
            Your labels, templates, data and files stay yours. You give us permission to store, copy, process and transmit them only as needed to
            run the service for you and your team, including sending them to the printers and devices you choose. You are responsible for having the
            right to use what you upload and print, including logos, fonts, product data and personal data of your own customers. For personal data
            you put into the service, you are its controller and we process it for you as described in our <a href="/privacy">privacy policy</a>.
          </p>

          <h2>5. Fair use</h2>
          <ul>
            <li>Do not break the law with the service, or use it to print labels that deceive people, for example counterfeit or misleading product labels.</li>
            <li>Do not attack, probe, overload or work around the limits or security of the service, or access other people&rsquo;s accounts.</li>
            <li>Do not resell the service, or share one account among more people or print stations than your plan allows.</li>
            <li>Keep automated use (the Print API, webhooks, schedules) within reasonable volumes for your plan; ask us about higher volumes.</li>
          </ul>
          <p>If an account breaks these rules or puts the service at risk, we may suspend it. We will tell you why and, where we can, give you a chance to fix it first.</p>

          <h2>6. The service</h2>
          <p>
            We work to keep LL Studio Cloud available and your data safe, and we improve it over time. Printing to a printer connected to the same
            device works without the internet; cloud features need our servers and your connection. We do not promise the service will be free of
            interruptions or errors, and we may change or stop features with reasonable notice. If we ever close LL Studio Cloud, we will give at
            least 90 days&rsquo; notice and a way to export your labels; the apps keep working with your own server or on their own.
          </p>

          <h2>7. Updates</h2>
          <p>
            The official apps check for new versions and offer to install them. Updates are signed by us, and the apps install nothing whose signature
            does not match.
          </p>

          <h2>8. Ending</h2>
          <p>
            You can delete your account at any time in the app or on your account page. We may end these terms for an account that seriously or
            repeatedly breaks them. After an account ends, its synced data is deleted as described in the privacy policy.
          </p>

          <h2>9. Liability</h2>
          <p>
            Check labels before relying on them: you are responsible for what you print, including the correctness of prices, barcodes, regulatory
            and shipping information. The service is provided &ldquo;as is&rdquo; to the extent the law allows. We are not liable for indirect or
            consequential losses such as lost profits, lost data you could have exported, or wasted label stock. Our total liability for any claim
            is limited to what you paid us in the 12 months before it arose. None of this limits liability that cannot be limited by law, such as
            for fraud, or your rights as a consumer where those apply.
          </p>

          <h2>10. Law and disputes</h2>
          <p>
            These terms are governed by the laws of India. Write to us first and we will try to settle any problem in good faith. Otherwise the courts
            at Kolkata, West Bengal have jurisdiction, without taking away a consumer&rsquo;s right to go to the courts where they live.
          </p>

          <h2>11. Changes to these terms</h2>
          <p>
            We will post changes here with a new date and tell account holders at least 30 days before a change that affects them takes effect. If you
            do not agree, you can cancel and delete your account before then.
          </p>

          <h2>12. Contact</h2>
          <p>
            <a href="mailto:hello@p2label.com">hello@p2label.com</a>
          </p>
        </div>
      </section>
    </>
  );
}
