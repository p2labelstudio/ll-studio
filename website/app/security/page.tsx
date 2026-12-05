import type { Metadata } from "next";
import Link from "next/link";
import PageHead from "@/components/PageHead";

export const metadata: Metadata = {
  title: "Security",
  description: "How LL Studio protects accounts, labels and print jobs, and what it does not protect yet.",
};

export default function Security() {
  return (
    <>
      <PageHead
        title="What’s protected, and what isn’t."
        lead="Your labels and print jobs live on our servers so they can follow you between devices. Here is how that is secured."
        color="var(--field-1)"
      />

      <section className="band" aria-labelledby="se-yes">
        <h2 id="se-yes" className="h2" data-rv>
          In place today
        </h2>
        <ul className="row-list" style={{ marginTop: 40 }}>
          <li data-rv>
            <h3>Accounts</h3>
            <p>Email and password. Passwords are hashed with scrypt, repeated failures lock the account for a while, and each device gets its own session token, stored hashed on our side.</p>
          </li>
          <li data-rv>
            <h3>In transit</h3>
            <p>Everything between your devices and our servers goes over HTTPS.</p>
          </li>
          <li data-rv>
            <h3>Separation</h3>
            <p>Each account sees only its own documents, devices and print jobs.</p>
          </li>
          <li data-rv>
            <h3>Where it lives</h3>
            <p>The backend runs on Convex, in the EU-West-1 region. Large items such as label images are kept in its file storage.</p>
          </li>
          <li data-rv>
            <h3>Works offline</h3>
            <p>Labels are stored on your device first, so nothing about printing to your own printer depends on our servers.</p>
          </li>
        </ul>
      </section>

      <section className="band on-field" style={{ background: "var(--field-4)" }} aria-labelledby="se-no">
        <h2 id="se-no" className="h2" data-rv>
          Not there yet
        </h2>
        <div className="cols">
          <div className="col-a lead" data-rv>
            We would rather tell you now than have you find out later.
          </div>
          <div className="col-b body" data-rv>
            <p>
              Data is not end-to-end encrypted. Labels, data files and print jobs are stored on our backend as ordinary JSON or files, and the
              service operator could technically read them. If that does not fit your policy, tell us. Optional end-to-end encryption for
              Enterprise is something we are looking at.
            </p>
            <p>
              Some organisation features, such as single sign-on and audit exports, are arriving with the paid plans.{" "}
              <Link href="/contact?topic=enterprise" className="link" style={{ color: "#000" }}>
                Ask what is live today
              </Link>
              .
            </p>
          </div>
        </div>
      </section>
    </>
  );
}
