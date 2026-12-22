import type { ReactNode } from "react";

/** Title block for inner pages: a flat field of colour with the page's one h1. */
export default function PageHead({
  title,
  lead,
  color = "var(--field-2)",
  compact = false,
  children,
}: {
  title: ReactNode;
  lead: ReactNode;
  color?: string;
  /** Shorter, where the page's own content should show on the first screen. */
  compact?: boolean;
  children?: ReactNode;
}) {
  return (
    <section className={compact ? "phead phead-compact" : "phead"} style={{ background: color }}>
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
