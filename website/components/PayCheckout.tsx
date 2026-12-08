"use client";

import { useEffect, useState } from "react";
import { PORTAL } from "@/lib/site";

const API = (process.env.NEXT_PUBLIC_API_URL ?? "https://api.p2label.com").replace(/\/$/, "");

type Paddle = { Environment: { set: (e: string) => void }; Initialize: (o: Record<string, unknown>) => void };

/**
 * Loads Paddle.js as soon as the page opens, as Paddle requires of the default payment link.
 * Paddle.js then opens the checkout for the transaction in the address (?_ptxn=…) by itself.
 */
export default function PayCheckout() {
  const [state, setState] = useState<"loading" | "open" | "none" | "error">("loading");

  useEffect(() => {
    const txn = new URLSearchParams(window.location.search).get("_ptxn");
    (async () => {
      const r = await fetch(`${API}/billing/paddle`);
      const cfg = (await r.json()) as { environment: "sandbox" | "production" | null; clientToken: string | null };
      if (!cfg.clientToken || (cfg.environment !== "sandbox" && cfg.environment !== "production")) return setState("error");
      await new Promise<void>((res, rej) => {
        const s = document.createElement("script");
        s.src = "https://cdn.paddle.com/paddle/v2/paddle.js";
        s.onload = () => res();
        s.onerror = () => rej(new Error("paddle.js"));
        document.head.appendChild(s);
      });
      const P = (window as unknown as { Paddle: Paddle }).Paddle;
      if (cfg.environment === "sandbox") P.Environment.set("sandbox");
      P.Initialize({ token: cfg.clientToken, checkout: { settings: { displayMode: "overlay", variant: "one-page", successUrl: `${PORTAL}/account` } } });
      setState(txn ? "open" : "none");
    })().catch(() => setState("error"));
  }, []);

  if (state === "loading") return <p className="lead">Opening checkout…</p>;
  if (state === "open") return <p className="lead">Checkout is open. If you closed it, reload this page.</p>;
  return (
    <div className="prose">
      <p className="lead">
        {state === "error" ? "Payments aren't available right now. You have not been charged." : "There's nothing to pay here. Choose a plan from your account."}
      </p>
      <p>
        <a className="btn btn-ghost" href={`${PORTAL}/account`}>
          Go to your account
        </a>
      </p>
    </div>
  );
}
