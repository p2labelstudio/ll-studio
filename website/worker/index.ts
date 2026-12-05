// p2label.com on Cloudflare: the exported site (out/) as static assets, plus
//   /api/geo      the visitor's country from Cloudflare's edge (the site shows rupees in India)
//   /api/contact  the contact form: checks the Turnstile challenge, emails the message to us
//                 (CONTACT_TO, through Cloudflare Email Routing) and a confirmation to the
//                 sender, through Resend
// Secrets (wrangler secret put): RESEND_API_KEY, TURNSTILE_SECRET, CONTACT_TO.
// Vars (wrangler.jsonc): EMAIL_FROM. Binding: NOTIFY (send_email).
import { notify, type SendEmail } from "./notify";

interface Env {
  ASSETS: { fetch(request: Request): Promise<Response> };
  /** Cloudflare Email Routing: our copy of each message, free and outside Resend's quota. */
  NOTIFY?: SendEmail;
  RESEND_API_KEY?: string;
  TURNSTILE_SECRET?: string;
  CONTACT_TO?: string;
  EMAIL_FROM?: string;
}

const SITE_HOSTS = new Set(["p2label.com", "www.p2label.com", "localhost", "127.0.0.1"]);

function field(body: Record<string, unknown>, name: string, max: number): string {
  const v = body[name];
  return typeof v === "string" ? v.trim().slice(0, max) : "";
}

const esc = (s: string) => s.replace(/[&<>"']/g, (c) => `&#${c.charCodeAt(0)};`);

/** Cloudflare Turnstile: true when the visitor passed the challenge on our form. */
async function human(token: string, ip: string | null, secret: string): Promise<boolean> {
  if (!token) return false;
  const form = new FormData();
  form.append("secret", secret);
  form.append("response", token);
  if (ip) form.append("remoteip", ip);
  const r = await fetch("https://challenges.cloudflare.com/turnstile/v0/siteverify", { method: "POST", body: form });
  const j = (await r.json().catch(() => ({}))) as { success?: boolean; hostname?: string; metadata?: { result_with_testing_key?: boolean } };
  // Cloudflare's testing keys (local runs) answer for "example.com"; the real secret never does.
  const ours = !j.hostname || SITE_HOSTS.has(j.hostname) || j.metadata?.result_with_testing_key === true;
  return j.success === true && ours;
}

/** The confirmation the sender gets: what happens next, and a copy of their message. */
function confirmation(name: string, topic: string, message: string): string {
  const first = esc(name.split(/\s+/)[0] || name);
  const body = esc(message).replace(/\n/g, "<br>");
  return `<!doctype html>
<html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width">
<meta name="color-scheme" content="light"><title>We have your message</title></head>
<body style="margin:0;padding:0;background:#f2f2f2;font-family:Arial,Helvetica,sans-serif;color:#111">
<table role="presentation" width="100%" cellpadding="0" cellspacing="0" style="background:#f2f2f2;padding:24px 12px">
<tr><td align="center">
<table role="presentation" width="100%" cellpadding="0" cellspacing="0" style="max-width:560px;background:#ffffff;border-radius:16px;overflow:hidden">
<tr><td style="background:#000;padding:22px 28px">
<span style="display:inline-block;background:#93f1f7;color:#000;font-weight:bold;font-size:15px;padding:5px 10px;border-radius:7px">LL</span>
<span style="color:#fff;font-size:19px;font-weight:bold;vertical-align:middle;margin-left:8px">LL Studio</span>
</td></tr>
<tr><td style="padding:30px 28px 8px">
<h1 style="margin:0 0 14px;font-size:24px;line-height:1.25">Thanks, ${first}. We have your message.</h1>
<p style="margin:0 0 14px;font-size:16px;line-height:1.55">A person from our team reads every message and will reply to this address, usually within one working day.</p>
<p style="margin:0 0 22px;font-size:16px;line-height:1.55">If you think of anything else, just reply to this email.</p>
</td></tr>
<tr><td style="padding:0 28px 26px">
<table role="presentation" width="100%" cellpadding="0" cellspacing="0" style="background:#f5f5f5;border-radius:12px">
<tr><td style="padding:16px 18px">
<p style="margin:0 0 6px;font-size:13px;color:#666">Your message · ${esc(topic)}</p>
<p style="margin:0;font-size:15px;line-height:1.55">${body}</p>
</td></tr></table>
</td></tr>
<tr><td style="padding:18px 28px 26px;border-top:1px solid #eee;font-size:13px;color:#666;line-height:1.5">
LL Studio · design labels once, print them from anywhere<br>
<a href="https://p2label.com" style="color:#111">p2label.com</a>
</td></tr>
</table>
</td></tr></table>
</body></html>`;
}

async function send(env: Env, mail: Record<string, unknown>): Promise<boolean> {
  const r = await fetch("https://api.resend.com/emails", {
    method: "POST",
    headers: { Authorization: `Bearer ${env.RESEND_API_KEY}`, "Content-Type": "application/json" },
    body: JSON.stringify({ from: env.EMAIL_FROM, ...mail }),
  });
  // Shows in the Worker's logs (wrangler tail, or the dashboard), the only place to see it.
  if (!r.ok) console.error("contact: Resend answered", r.status, await r.text());
  return r.ok;
}

async function contact(request: Request, env: Env): Promise<Response> {
  const json = (status: number, body: object) => Response.json(body, { status, headers: { "Cache-Control": "no-store" } });
  if (request.method !== "POST") return json(405, { error: "Use POST." });
  // Only this site's own form: other sites cannot post through it.
  const origin = URL.parse(request.headers.get("Origin") ?? "");
  if (!origin || !SITE_HOSTS.has(origin.hostname)) return json(403, { error: "Not allowed." });
  if (!env.RESEND_API_KEY || !env.EMAIL_FROM || !env.CONTACT_TO || !env.TURNSTILE_SECRET) {
    return json(503, { error: "The contact form is not set up yet." });
  }

  const body = (await request.json().catch(() => null)) as Record<string, unknown> | null;
  if (!body) return json(400, { error: "The message could not be read." });
  // The hidden field only bots fill in: pretend it worked and send nothing.
  if (field(body, "website", 200)) return json(200, { ok: true });
  const name = field(body, "name", 120);
  const email = field(body, "email", 200);
  const topic = field(body, "topic", 80) || "Contact form";
  const message = field(body, "message", 5000);
  if (!name || !message || !/^[^\s@<>]+@[^\s@<>]+\.[^\s@<>]+$/.test(email)) {
    return json(400, { error: "Please fill in your name, a valid email address and a message." });
  }
  if (!(await human(field(body, "cf-turnstile-response", 4096), request.headers.get("CF-Connecting-IP"), env.TURNSTILE_SECRET))) {
    return json(400, { error: "Please complete the check above the button and send again." });
  }

  const country = request.headers.get("cf-ipcountry") ?? "";
  const copy = {
    subject: `${topic}: ${name} <${email}>`,
    text: `${message}\n\n-- \nFrom: ${name} <${email}>\nTopic: ${topic}${country ? `\nCountry: ${country}` : ""}\nReply to this email to answer them.\nSent from the contact form on p2label.com`,
  };
  // Our copy through Cloudflare; Resend only if that fails, so the message is never lost.
  let ours = false;
  if (env.NOTIFY) {
    try {
      await notify(env.NOTIFY, { to: env.CONTACT_TO, replyTo: email, ...copy }, "contact@p2label.com", "LL Studio contact form");
      ours = true;
    } catch (e) {
      console.error("contact: Cloudflare email failed, using Resend", e);
    }
  }
  if (!ours) ours = await send(env, { to: [env.CONTACT_TO], reply_to: email, ...copy });
  if (!ours) return json(502, { error: "The message could not be sent just now." });
  // Their copy. Our copy already arrived, so a failure here still counts as sent.
  await send(env, {
    to: [email],
    reply_to: "hello@p2label.com",
    subject: "We have your message · LL Studio",
    html: confirmation(name, topic, message),
    text: `Thanks, ${name}. We have your message.\n\nA person from our team reads every message and will reply to this address, usually within one working day. If you think of anything else, just reply to this email.\n\nYour message (${topic}):\n${message}\n\nLL Studio · https://p2label.com`,
  });
  return json(200, { ok: true });
}

export default {
  async fetch(request: Request, env: Env): Promise<Response> {
    const url = new URL(request.url);
    if (url.hostname === "www.p2label.com") {
      url.hostname = "p2label.com";
      return Response.redirect(url.toString(), 301);
    }
    if (url.pathname === "/api/geo") {
      const country = (request.headers.get("cf-ipcountry") ?? "").toUpperCase();
      return Response.json({ country: country === "XX" || country === "T1" ? "" : country }, { headers: { "Cache-Control": "no-store" } });
    }
    if (url.pathname === "/api/contact") return contact(request, env);
    return env.ASSETS.fetch(request);
  },
};
