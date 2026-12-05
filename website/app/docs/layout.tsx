import type { ReactNode } from "react";
import DocsNav from "@/components/DocsNav";
import DocsPager from "@/components/DocsPager";
import { REPO } from "@/lib/site";

export default function DocsLayout({ children }: { children: ReactNode }) {
  return (
    <div className="docs">
      <aside className="docs-side">
        <DocsNav />
        <p className="docs-side-note">
          Something unclear? <a href={`${REPO}/issues`}>Open an issue</a> or <a href="/contact?topic=selfhost">write to us</a>.
        </p>
      </aside>
      <article className="docs-main prose">
        {children}
        <DocsPager />
      </article>
    </div>
  );
}
