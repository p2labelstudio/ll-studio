// Emails to our own inbox (the contact form's copy, usage alerts) go through Cloudflare
// Email Routing's send_email binding: free, and they don't use the email service's daily
// quota, which is kept for emails to customers. Cloudflare only delivers to addresses
// verified under Email Routing, which ours is.
import { EmailMessage } from "cloudflare:email";

export interface SendEmail {
  send(message: EmailMessage): Promise<void>;
}

const b64 = (s: string) => {
  const bytes = new TextEncoder().encode(s);
  let bin = "";
  for (const b of bytes) bin += String.fromCharCode(b);
  return btoa(bin);
};

/** A plain-text email as MIME. Header values are encoded, so no input can add headers. */
function mime(m: { from: string; fromName: string; to: string; subject: string; text: string; replyTo?: string }): string {
  const headers = [
    `From: =?UTF-8?B?${b64(m.fromName)}?= <${m.from}>`,
    `To: <${m.to}>`,
    ...(m.replyTo ? [`Reply-To: <${m.replyTo}>`] : []),
    `Subject: =?UTF-8?B?${b64(m.subject)}?=`,
    `Date: ${new Date().toUTCString()}`,
    `Message-ID: <${crypto.randomUUID()}@${m.from.split("@")[1]}>`,
    "MIME-Version: 1.0",
    "Content-Type: text/plain; charset=utf-8",
    "Content-Transfer-Encoding: base64",
  ];
  const body = b64(m.text).replace(/.{76}/g, "$&\r\n");
  return `${headers.join("\r\n")}\r\n\r\n${body}\r\n`;
}

/**
 * Sends a plain-text email to one of our own verified addresses. `replyTo` must already be
 * a checked address (no spaces or angle brackets). Throws when Cloudflare refuses it.
 */
export async function notify(
  binding: SendEmail,
  m: { to: string; subject: string; text: string; replyTo?: string },
  from = "notify@p2label.com",
  fromName = "LL Studio",
) {
  if (/[\s<>]/.test(m.to) || (m.replyTo && /[\s<>]/.test(m.replyTo))) throw new Error("notify: bad address");
  await binding.send(new EmailMessage(from, m.to, mime({ ...m, from, fromName })));
}
