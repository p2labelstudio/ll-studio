"use client";

import { useSearchParams } from "next/navigation";
import { useEffect, useRef, useState } from "react";
import { track } from "./Analytics";

const TO = process.env.NEXT_PUBLIC_CONTACT_EMAIL ?? "hello@p2label.com";
const SITE_KEY = process.env.NEXT_PUBLIC_TURNSTILE_SITE_KEY ?? "";
const TURNSTILE_SRC = "https://challenges.cloudflare.com/turnstile/v0/api.js?render=explicit";

type Turnstile = {
  render(el: HTMLElement, opts: { sitekey: string; theme: string; size: string; "response-field-name": string }): string;
  reset(id?: string): void;
  remove(id: string): void;
};
declare global {
  interface Window {
    turnstile?: Turnstile;
  }
}

/** Loads Cloudflare's Turnstile script once per page, however often the form mounts. */
function loadTurnstile(): Promise<Turnstile> {
  if (window.turnstile) return Promise.resolve(window.turnstile);
  let s = document.querySelector<HTMLScriptElement>(`script[src="${TURNSTILE_SRC}"]`);
  if (!s) {
    s = document.createElement("script");
    s.src = TURNSTILE_SRC;
    s.async = true;
    document.head.append(s);
  }
  return new Promise((resolve, reject) => {
    s.addEventListener("load", () => (window.turnstile ? resolve(window.turnstile) : reject(new Error("Turnstile missing"))));
    s.addEventListener("error", () => reject(new Error("Turnstile did not load")));
  });
}

const topics: Record<string, string> = {
  sales: "Plans and pricing",
  enterprise: "Enterprise and organisations",
  support: "Help with the app",
  billing: "Billing and refunds",
  selfhost: "Running your own server",
  printers: "Printer support",
  other: "Something else",
};

type State = { kind: "idle" | "sending" | "sent" } | { kind: "error"; text: string };

/** Sends the message through the site's /api/contact (worker/index.ts), which emails us. */
export default function ContactForm() {
  const params = useSearchParams();
  const initial = params.get("topic");
  const [topic, setTopic] = useState(initial && topics[initial] ? initial : "sales");
  const [state, setState] = useState<State>({ kind: "idle" });
  const status = useRef<HTMLParagraphElement>(null);
  const check = useRef<HTMLDivElement>(null);
  const widget = useRef<string | null>(null);

  // The spam check (Cloudflare Turnstile): usually invisible, sometimes one click.
  useEffect(() => {
    if (!SITE_KEY) return;
    let gone = false;
    loadTurnstile()
      .then((t) => {
        if (gone || !check.current || widget.current) return;
        widget.current = t.render(check.current, { sitekey: SITE_KEY, theme: "dark", size: "flexible", "response-field-name": "cf-turnstile-response" });
      })
      .catch(() => setState({ kind: "error", text: "The spam check could not load (an ad blocker?)." }));
    return () => {
      gone = true;
      if (widget.current) window.turnstile?.remove(widget.current);
      widget.current = null;
    };
  }, []);

  const onSubmit = async (e: React.FormEvent<HTMLFormElement>) => {
    e.preventDefault();
    if (state.kind === "sending") return;
    const form = e.currentTarget;
    const data = Object.fromEntries(new FormData(form));
    setState({ kind: "sending" });
    try {
      const r = await fetch("/api/contact", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ ...data, topic: topics[topic] }),
      });
      const j = (await r.json().catch(() => ({}))) as { error?: string };
      if (!r.ok) throw new Error(j.error ?? "The message could not be sent.");
      form.reset();
      setState({ kind: "sent" });
      track("form_submit", { form: "contact", topic });
    } catch (err) {
      setState({ kind: "error", text: err instanceof Error ? err.message : "The message could not be sent." });
    }
    // A challenge answer works once: get a fresh one for the next message.
    if (widget.current) window.turnstile?.reset(widget.current);
    status.current?.focus();
  };

  return (
    <form className="form" onSubmit={onSubmit}>
      <label>
        What is it about?
        <select name="topicKey" value={topic} onChange={(e) => setTopic(e.target.value)}>
          {Object.entries(topics).map(([k, v]) => (
            <option key={k} value={k}>
              {v}
            </option>
          ))}
        </select>
      </label>
      <label>
        Your name
        <input name="name" autoComplete="name" maxLength={120} required />
      </label>
      <label>
        Email
        <input name="email" type="email" autoComplete="email" maxLength={200} required />
      </label>
      <label>
        Message
        <textarea name="message" maxLength={5000} required />
      </label>
      {/* Left empty by people; filled in by spam bots, which the server then ignores. */}
      <label className="hp" aria-hidden="true">
        Leave this empty
        <input name="website" tabIndex={-1} autoComplete="off" />
      </label>
      <div ref={check} className="turnstile" />
      <div>
        <button className="btn" type="submit" disabled={state.kind === "sending"}>
          {state.kind === "sending" ? "Sending…" : "Send message"}
        </button>
      </div>
      <p ref={status} tabIndex={-1} role="status" className="form-status">
        {state.kind === "sent" && "Thank you. Your message is with us; we answer by email, usually within a working day."}
        {state.kind === "error" && (
          <>
            {state.text} You can also write to <a href={`mailto:${TO}`}>{TO}</a>.
          </>
        )}
      </p>
    </form>
  );
}
