"use client";

import { useEffect, useState } from "react";
import { NXGN } from "@/lib/site";

/** "Find us on NxGn Tools" until our launch day there, "Featured on" from then, with no redeploy. */
export default function NxgnBadge() {
  const [launched, setLaunched] = useState(false);
  useEffect(() => setLaunched(Date.now() >= Date.parse(NXGN.launch)), []);
  return (
    <a href={NXGN.url} target="_blank" rel="noopener">
      <img
        src={`https://www.nxgntools.com/api/embed/ll-studio?type=${launched ? "FEATURED_ON" : "FIND_US_ON"}`}
        alt={launched ? "Featured on NxGn Tools" : "Find us on NxGn Tools"}
        width={260}
        height={48}
        loading="lazy"
        decoding="async"
      />
    </a>
  );
}
