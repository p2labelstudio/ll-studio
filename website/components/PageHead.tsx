import type { ReactNode } from "react";

/** Title block for inner pages: a flat field of colour with the page's one h1. */
export default function PageHead({
  title,
  lead,
  color = "var(--field-2)",
  children,
}: {
  title: ReactNode;
  lead: ReactNode;
  color?: string;
  children?: ReactNode;
}) {
  return (
    <section className="phead" style={{ background: color }}>
      <h1 data-rv>{title}</h1>
      <p className="phead-lead" data-rv style={{ ["--d" as string]: "80ms" }}>
        {lead}
      </p>
      {children && (
        <div className="phead-act" data-rv style={{ ["--d" as string]: "140ms" }}>
          {children}
        </div>
      )}
    </section>
  );
}
