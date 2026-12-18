"use client";

import { useEffect } from "react";
import { watchPage } from "@/lib/telemetry";

// Website analytics (Lumevo agent tracker; see the privacy page). Configured in
// .env.production, so builds without those settings (forks, local runs) track nothing.
// Page views, clicks and scrolling are recorded by the SDK itself, client-side navigation
// included; lib/telemetry.ts adds script errors and page speed; this adds named events:
//   track("form_submit", {...}) from code, through the queue below, and
//   data-track="file_download" data-track-props='{"platform":"windows"}' on any link or button.
const API = process.env.NEXT_PUBLIC_TRACKER_URL ?? "";
const PROJECT = process.env.NEXT_PUBLIC_TRACKER_PROJECT ?? "";
const KEY = process.env.NEXT_PUBLIC_TRACKER_KEY ?? "";
const HOSTS = ["p2label.com", "www.p2label.com"];

type Queue = { queue: unknown[][]; track?: (...a: unknown[]) => void; identify?: (...a: unknown[]) => void };
declare global {
  interface Window {
    __AT?: Queue;
    AgentTracker?: { init(o: { projectId: string; trackingKey: string; apiUrl: string }): void };
  }
}

/** Records a named event; safe to call before (or without) the tracker loading. */
export function track(name: string, data?: Record<string, unknown>) {
  if (typeof window === "undefined") return;
  const at = (window.__AT ??= { queue: [] });
  if (at.track) at.track(name, data);
  else at.queue.push(["track", name, data]);
}

function props(el: Element): Record<string, unknown> | undefined {
  const raw = el.getAttribute("data-track-props");
  if (!raw) return undefined;
  try {
    return JSON.parse(raw) as Record<string, unknown>;
  } catch {
    return { props: raw }; // Malformed markup: keep the text rather than lose the event.
  }
}

export default function Analytics() {
  useEffect(() => {
    if (!API || !PROJECT || !KEY || !HOSTS.includes(window.location.hostname)) return;
    const at = (window.__AT ??= { queue: [] });
    for (const m of ["track", "identify", "setUser", "setSession"] as const) {
      (at as Record<string, unknown>)[m] ??= (...args: unknown[]) => at.queue.push([m, ...args]);
    }
    if (!document.querySelector(`script[data-at-sdk]`)) {
      const s = document.createElement("script");
      s.async = true;
      s.src = `${API}/sdk/agent-tracker.min.js`;
      s.dataset.atSdk = "";
      s.onload = () => window.AgentTracker?.init({ projectId: PROJECT, trackingKey: KEY, apiUrl: API });
      document.head.append(s);
    }
    const onClick = (e: MouseEvent) => {
      const el = (e.target as Element | null)?.closest("[data-track]");
      if (el) track(el.getAttribute("data-track") ?? "click", props(el));
    };
    document.addEventListener("click", onClick, { capture: true });
    watchPage(track);
    return () => document.removeEventListener("click", onClick, { capture: true });
  }, []);
  return null;
}
