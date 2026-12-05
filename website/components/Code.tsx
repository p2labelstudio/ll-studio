"use client";

import { useRef, useState } from "react";

/** A command or file to copy: scrolls sideways on small screens (also from the keyboard) and
 *  has a Copy button that says whether it worked. */
export default function Code({ label, children }: { label: string; children: string }) {
  const [said, setSaid] = useState("");
  const timer = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);

  const copy = async () => {
    clearTimeout(timer.current);
    try {
      await navigator.clipboard.writeText(children);
      setSaid("Copied");
    } catch {
      setSaid("Could not copy: select the text instead");
    }
    timer.current = setTimeout(() => setSaid(""), 2500);
  };

  return (
    <div className="codeblock">
      <div className="codeblock-scroll" tabIndex={0} role="region" aria-label={label}>
        <pre>
          <code>{children}</code>
        </pre>
      </div>
      <button type="button" className="codeblock-copy" onClick={copy}>
        Copy
      </button>
      <span className="codeblock-said" role="status">
        {said}
      </span>
    </div>
  );
}
