import { Children, cloneElement, isValidElement, type ReactElement, type ReactNode } from "react";

type Heading = { id: string; text: string };

const textOf = (node: ReactNode): string =>
  typeof node === "string" || typeof node === "number"
    ? String(node)
    : Array.isArray(node)
      ? node.map(textOf).join("")
      : isValidElement<{ children?: ReactNode }>(node)
        ? textOf(node.props.children)
        : "";

const slugOf = (text: string) => text.toLowerCase().replace(/[^a-z0-9]+/g, "-").replace(/^-|-$/g, "");

/**
 * Gives the article's section headings (its top-level <h2>s) ids, and lists them for
 * "On this page". Done on the server: the page needs no script for it.
 */
export function withHeadings(children: ReactNode): { body: ReactNode[]; headings: Heading[] } {
  const headings: Heading[] = [];
  const body = Children.map(children, (child) => {
    if (!isValidElement(child) || child.type !== "h2") return child;
    const el = child as ReactElement<{ id?: string; children?: ReactNode }>;
    const text = textOf(el.props.children);
    const id = el.props.id ?? slugOf(text);
    headings.push({ id, text });
    return cloneElement(el, { id });
  }) ?? [];
  return { body, headings };
}

/** "On this page": hidden for short articles. */
export default function OnThisPage({ headings }: { headings: Heading[] }) {
  if (headings.length < 3) return null;
  return (
    <nav className="rail-card rail-toc" aria-label="On this page">
      <p className="rail-h">On this page</p>
      <ol className="toc">
        {headings.map((h) => (
          <li key={h.id}>
            <a href={`#${h.id}`}>{h.text}</a>
          </li>
        ))}
      </ol>
    </nav>
  );
}
