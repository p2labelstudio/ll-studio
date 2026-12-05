import type { Metadata } from "next";
import { Suspense } from "react";
import PageHead from "@/components/PageHead";
import ContactForm from "@/components/ContactForm";

export const metadata: Metadata = {
  title: "Contact",
  description: "Talk to a person about plans, printers, organisations or help with the app.",
};

export default function Contact() {
  return (
    <>
      <PageHead
        title="Write to us. A person answers."
        lead="Questions before you subscribe, a printer we should support, or a team that needs more than the plans cover."
        color="var(--field-3)"
      />
      <section className="band" aria-labelledby="ct-h">
        <h2 id="ct-h" className="sr-only">
          Contact form
        </h2>
        <Suspense fallback={null}>
          <ContactForm />
        </Suspense>
      </section>
    </>
  );
}
