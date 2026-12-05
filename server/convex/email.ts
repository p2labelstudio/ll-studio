"use node";
// Email for invitations and password resets. Optional: without settings nothing is sent
// and the apps show invitation codes to pass on by hand.
//
// Settings (environment variables of the deployment, `npx convex env set NAME value`):
//   SMTP_URL     smtp(s)://user:password@host:port   any mail server or relay
//   RESEND_API_KEY                                    or Resend's HTTP API instead
//   EMAIL_FROM   "LL Studio <labels@example.com>"     the sender address
import { v } from "convex/values";
import nodemailer from "nodemailer";
import { internalAction } from "./_generated/server";

export const send = internalAction({
  args: { to: v.string(), subject: v.string(), text: v.string() },
  handler: async (_ctx, { to, subject, text }) => {
    const from = process.env.EMAIL_FROM;
    if (!from) return { sent: false, reason: "not_configured" };
    if (process.env.SMTP_URL) {
      const transport = nodemailer.createTransport(process.env.SMTP_URL);
      await transport.sendMail({ from, to, subject, text });
      return { sent: true };
    }
    if (process.env.RESEND_API_KEY) {
      const r = await fetch("https://api.resend.com/emails", {
        method: "POST",
        headers: { Authorization: `Bearer ${process.env.RESEND_API_KEY}`, "Content-Type": "application/json" },
        body: JSON.stringify({ from, to, subject, text }),
      });
      if (!r.ok) throw new Error(`Email was not sent (${r.status}): ${(await r.text()).slice(0, 200)}`);
      return { sent: true };
    }
    return { sent: false, reason: "not_configured" };
  },
});
