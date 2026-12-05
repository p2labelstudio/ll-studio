"use node";
// Sign-up, sign-in and passwords. These hash passwords with scrypt, which needs the Node
// runtime; everything they store goes through the mutations in `accounts.ts`.
//
// Who may create an account on a self-hosted server (environment variable SIGNUPS):
//   "invite" (default)  the first account, then only addresses someone invited
//   "open"              anyone who can reach the server
//   "closed"            nobody; the owner adds people with admin:createAccount
import { ConvexError, v } from "convex/values";
import { randomBytes, scryptSync, timingSafeEqual } from "node:crypto";
import { internal } from "./_generated/api";
import { action, internalAction } from "./_generated/server";
import { emailConfigured } from "./emailConfig";

const credentials = { email: v.string(), password: v.string(), device: v.string() };

function cleanEmail(email: string): string {
  const e = email.trim().toLowerCase();
  if (e.length > 200 || !/^[^@\s]+@[^@\s]+\.[^@\s]+$/.test(e)) throw new ConvexError("bad_email");
  return e;
}

function checkPassword(password: string) {
  if (password.length < 8 || password.length > 200) throw new ConvexError("weak_password");
}

export function hash(password: string, salt: string): string {
  return scryptSync(password.normalize("NFKC"), Buffer.from(salt, "hex"), 32).toString("hex");
}

/** A code of decimal digits, easy to type from an email. */
function digits(n: number): string {
  let out = "";
  for (const b of randomBytes(n)) out += String(b % 10);
  return out;
}

function matches(password: string, user: { salt: string; hash: string }): boolean {
  const given = Buffer.from(hash(password.slice(0, 200), user.salt), "hex");
  return timingSafeEqual(given, Buffer.from(user.hash, "hex"));
}

export const signUp = action({
  args: credentials,
  handler: async (ctx, { email, password, device }): Promise<{ token: string; email: string }> => {
    const e = cleanEmail(email);
    checkPassword(password);
    const policy = (process.env.SIGNUPS ?? "invite").toLowerCase();
    if (policy !== "open") {
      const { accounts, invited } = await ctx.runQuery(internal.accounts.signupCheck, { email: e });
      // The first account on a fresh server is always allowed: it becomes the owner.
      if (accounts > 0 && (policy === "closed" || !invited)) throw new ConvexError("signups_closed");
    }
    const salt = randomBytes(16).toString("hex");
    const token = randomBytes(32).toString("hex");
    await ctx.runMutation(internal.accounts.create, { email: e, salt, hash: hash(password, salt), token, device: device.slice(0, 80) });
    return { token, email: e };
  },
});

export const signIn = action({
  args: credentials,
  handler: async (ctx, { email, password, device }): Promise<{ token: string; email: string }> => {
    const e = cleanEmail(email);
    const user = await ctx.runQuery(internal.accounts.lookup, { email: e });
    // The same answer for an unknown address and a wrong password.
    if (!user) throw new ConvexError("wrong_login");
    if (user.lockedUntil > Date.now()) throw new ConvexError("locked");
    const ok = matches(password, user);
    if (ok && user.disabled) throw new ConvexError("account_disabled");
    const token = randomBytes(32).toString("hex");
    await ctx.runMutation(internal.accounts.signedIn, { userId: user._id, ok, token, device: device.slice(0, 80) });
    if (!ok) throw new ConvexError("wrong_login");
    return { token, email: e };
  },
});

/** Changes the password of a signed-in account; its other devices are signed out. */
export const changePassword = action({
  args: { token: v.string(), current: v.string(), password: v.string() },
  handler: async (ctx, { token, current, password }) => {
    checkPassword(password);
    const user = await ctx.runQuery(internal.accounts.byToken, { token });
    if (!user) throw new ConvexError("signed_out");
    if (!matches(current, user)) throw new ConvexError("wrong_login");
    const salt = randomBytes(16).toString("hex");
    await ctx.runMutation(internal.accounts.setPassword, { userId: user._id, salt, hash: hash(password, salt), keepToken: token });
  },
});

/**
 * Sends a reset code by email. Always answers the same way, whether or not the address has
 * an account; without email set up it answers `no_email` (the owner resets it instead).
 */
export const requestReset = action({
  args: { email: v.string() },
  handler: async (ctx, { email }) => {
    if (!emailConfigured()) throw new ConvexError("no_email");
    const e = cleanEmail(email);
    const code = digits(8);
    const sent = await ctx.runMutation(internal.accounts.newReset, { email: e, code });
    const message = {
      to: e,
      subject: "Your LL Studio password reset code",
      text: `Your code is ${code}. It works for 30 minutes.\n\nIf you did not ask for it, ignore this email.`,
    };
    if (sent) await ctx.runAction(internal.email.send, message);
    return { ok: true };
  },
});

/** Sets a new password with an emailed code; every device is signed out. */
export const resetPassword = action({
  args: { email: v.string(), code: v.string(), password: v.string() },
  handler: async (ctx, { email, code, password }) => {
    checkPassword(password);
    const e = cleanEmail(email);
    const salt = randomBytes(16).toString("hex");
    await ctx.runMutation(internal.accounts.useReset, { email: e, code: code.trim(), salt, hash: hash(password, salt) });
  },
});

/** For the server's owner: `npx convex run auth:setPasswordAdmin '{"email":"…","password":"…"}'`. */
export const setPasswordAdmin = internalAction({
  args: { email: v.string(), password: v.string() },
  handler: async (ctx, { email, password }) => {
    checkPassword(password);
    const user = await ctx.runQuery(internal.accounts.lookup, { email: cleanEmail(email) });
    if (!user) throw new ConvexError("not_found");
    const salt = randomBytes(16).toString("hex");
    await ctx.runMutation(internal.accounts.setPassword, { userId: user._id, salt, hash: hash(password, salt) });
    return { ok: true };
  },
});

/** For the server's owner: makes an account without a sign-up (works with SIGNUPS=closed). */
export const createAccount = internalAction({
  args: { email: v.string(), password: v.string() },
  handler: async (ctx, { email, password }) => {
    const e = cleanEmail(email);
    checkPassword(password);
    const salt = randomBytes(16).toString("hex");
    await ctx.runMutation(internal.accounts.create, { email: e, salt, hash: hash(password, salt), token: randomBytes(32).toString("hex"), device: "Created by the server owner" });
    return { ok: true };
  },
});
