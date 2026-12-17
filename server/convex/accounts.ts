import { ConvexError, v } from "convex/values";
import type { Id } from "./_generated/dataModel";
import type { MutationCtx } from "./_generated/server";
import { internalMutation, internalQuery, mutation, query } from "./_generated/server";
import { account, sha256 } from "./lib";
import { dropFile } from "./workspace";
import { recordBy, recordUser } from "./ext";
import { ensureOrg, entitledRead } from "./orgs";

const MAX_SESSIONS = 20;

export const lookup = internalQuery({
  args: { email: v.string() },
  handler: (ctx, { email }) =>
    ctx.db
      .query("users")
      .withIndex("by_email", (q) => q.eq("email", email))
      .first(),
});

export const create = internalMutation({
  args: { email: v.string(), salt: v.string(), hash: v.string(), token: v.string(), device: v.string() },
  handler: async (ctx, { email, salt, hash, token, device }) => {
    const taken = await ctx.db
      .query("users")
      .withIndex("by_email", (q) => q.eq("email", email))
      .first();
    if (taken) throw new ConvexError("email_taken");
    const now = Date.now();
    const userId = await ctx.db.insert("users", { email, salt, hash, created: now, rev: 0, failures: 0, lockedUntil: 0 });
    await ctx.db.insert("sessions", { userId, tokenHash: await sha256(token), device, created: now, seen: now });
    // A new account joins the team that invited it, or starts its own.
    await ensureOrg(ctx, (await ctx.db.get(userId))!);
    await recordUser(ctx, (await ctx.db.get(userId))!, device, "account.signup");
  },
});

export const signedIn = internalMutation({
  args: { userId: v.id("users"), ok: v.boolean(), token: v.string(), device: v.string() },
  handler: async (ctx, { userId, ok, token, device }) => {
    const user = await ctx.db.get(userId);
    if (!user) return;
    const now = Date.now();
    if (!ok) {
      // Five wrong passwords in a row lock sign-in for fifteen minutes.
      const failures = user.failures + 1;
      await ctx.db.patch(userId, failures >= 5 ? { failures: 0, lockedUntil: now + 15 * 60_000 } : { failures });
      await recordUser(ctx, user, device, "account.signin_failed", "", failures >= 5 ? "locked for 15 minutes" : "");
      return;
    }
    await ctx.db.patch(userId, { failures: 0, lockedUntil: 0 });
    const sessions = await ctx.db
      .query("sessions")
      .withIndex("by_user", (q) => q.eq("userId", userId))
      .collect();
    // Oldest devices are signed out once an account has too many.
    for (const old of sessions.sort((a, b) => a.created - b.created).slice(0, Math.max(0, sessions.length + 1 - MAX_SESSIONS))) {
      await ctx.db.delete(old._id);
    }
    await ctx.db.insert("sessions", { userId, tokenHash: await sha256(token), device, created: now, seen: now });
    await recordUser(ctx, user, device, "account.signin");
  },
});

export const me = query({
  args: { token: v.string() },
  handler: async (ctx, { token }) => {
    const user = await account(ctx, token);
    const sessions = await ctx.db
      .query("sessions")
      .withIndex("by_user", (q) => q.eq("userId", user._id))
      .collect();
    const { ent } = await entitledRead(ctx, user);
    return { email: user.email, rev: user.rev, devices: sessions.map((s) => s.device), plan: ent?.plan.id ?? "community", active: true };
  },
});

export const signOut = mutation({
  args: { token: v.string() },
  handler: async (ctx, { token }) => {
    const tokenHash = await sha256(token);
    const session = await ctx.db
      .query("sessions")
      .withIndex("by_token", (q) => q.eq("tokenHash", tokenHash))
      .first();
    if (session) {
      await recordBy(ctx, token, "account.signout");
      // Its printers stop being offered to the account's other devices.
      for (const h of await ctx.db.query("hosts").withIndex("by_session", (q) => q.eq("sessionId", session._id)).collect()) await ctx.db.delete(h._id);
      await ctx.db.delete(session._id);
    }
  },
});

/** Removes the account and everything it synced. Call until it returns `done`. */
export const deleteAccount = mutation({
  args: { token: v.string() },
  handler: async (ctx, { token }) => {
    const user = await account(ctx, token);
    // A full batch commits before the next call. Check every organization before
    // touching even the first personal document, including on resumed deletions.
    const memberships = await ctx.db.query("members").withIndex("by_user", (q) => q.eq("userId", user._id)).collect();
    for (const m of memberships) {
      const org = await ctx.db.get(m.orgId);
      if (!org || org.ownerId !== user._id) continue;
      const members = await ctx.db.query("members").withIndex("by_org", (q) => q.eq("orgId", m.orgId)).take(2);
      if (members.some((other) => other.userId !== user._id)) throw new ConvexError("transfer_first");
    }
    // Close the gap between batches. The membership checks above and this
    // marker commit atomically with the first batch, or all roll back.
    for (const m of memberships) {
      const org = await ctx.db.get(m.orgId);
      if (org?.ownerId === user._id && !org.deleting) await ctx.db.patch(org._id, { deleting: true });
    }
    const docs = await ctx.db
      .query("docs")
      .withIndex("by_user_rev", (q) => q.eq("userId", user._id))
      .take(200);
    for (const d of docs) {
      await ctx.db.delete(d._id);
      await dropFile(ctx, d.storageId);
    }
    if (docs.length === 200) return { done: false };
    // Organizations: an owner with other members must hand over first; one with nobody else
    // goes with the account, with its shared library and print log.
    for (const m of memberships) {
      const org = await ctx.db.get(m.orgId);
      if (org && org.ownerId === user._id) {
        const shared = await ctx.db.query("orgdocs").withIndex("by_org_rev", (q) => q.eq("orgId", org._id)).take(200);
        for (const d of shared) {
          await ctx.db.delete(d._id);
          await dropFile(ctx, d.storageId);
        }
        if (shared.length === 200) return { done: false };
        for (const p of await ctx.db.query("printers").withIndex("by_org", (q) => q.eq("orgId", org._id)).collect()) await ctx.db.delete(p._id);
        for (const i of await ctx.db.query("invites").withIndex("by_org", (q) => q.eq("orgId", org._id)).collect()) await ctx.db.delete(i._id);
        await ctx.db.delete(org._id);
      }
      await ctx.db.delete(m._id);
    }
    const sessions = await ctx.db
      .query("sessions")
      .withIndex("by_user", (q) => q.eq("userId", user._id))
      .collect();
    for (const s of sessions) await ctx.db.delete(s._id);
    for (const h of await ctx.db.query("hosts").withIndex("by_user", (q) => q.eq("userId", user._id)).collect()) await ctx.db.delete(h._id);
    for (const j of await ctx.db.query("jobs").withIndex("by_user", (q) => q.eq("userId", user._id)).collect()) {
      if (j.storageId) await ctx.storage.delete(j.storageId);
      await ctx.db.delete(j._id);
    }
    await recordUser(ctx, user, "", "account.delete");
    await ctx.db.delete(user._id);
    return { done: true };
  },
});

/** The account's signed-in devices, for the website's account page. */
export const devices = query({
  args: { token: v.string() },
  handler: async (ctx, { token }) => {
    const tokenHash = await sha256(token);
    const user = await account(ctx, token);
    const sessions = await ctx.db.query("sessions").withIndex("by_user", (q) => q.eq("userId", user._id)).collect();
    return sessions
      .map((s) => ({ id: s._id, device: s.device, created: s.created, seen: s.seen ?? s.created, current: s.tokenHash === tokenHash }))
      .sort((a, b) => b.seen - a.seen);
  },
});

/** Signs one of the account's devices out (from the website or another device). */
export const signOutDevice = mutation({
  args: { token: v.string(), id: v.string() },
  handler: async (ctx, { token, id }) => {
    const user = await account(ctx, token);
    const sid = ctx.db.normalizeId("sessions", id);
    const s = sid && (await ctx.db.get(sid));
    if (!s || s.userId !== user._id) throw new ConvexError("not_found");
    await recordBy(ctx, token, "account.signout_device", s.device);
    for (const h of await ctx.db.query("hosts").withIndex("by_session", (q) => q.eq("sessionId", s._id)).collect()) await ctx.db.delete(h._id);
    await ctx.db.delete(s._id);
  },
});

/** For sign-up: how many accounts the server has, and whether this address was invited. */
export const signupCheck = internalQuery({
  args: { email: v.string() },
  handler: async (ctx, { email }) => {
    const first = await ctx.db.query("users").first();
    const invite = await ctx.db.query("invites").withIndex("by_email", (q) => q.eq("email", email)).first();
    return { accounts: first ? 1 : 0, invited: !!invite && invite.expires > Date.now() };
  },
});

/** The account behind a session token (for actions), or null. */
export const byToken = internalQuery({
  args: { token: v.string() },
  handler: async (ctx, { token }) => {
    const tokenHash = await sha256(token);
    const s = await ctx.db.query("sessions").withIndex("by_token", (q) => q.eq("tokenHash", tokenHash)).first();
    return s ? await ctx.db.get(s.userId) : null;
  },
});

/** Stores a new password and signs out every device except `keepToken`'s. */
export const setPassword = internalMutation({
  args: { userId: v.id("users"), salt: v.string(), hash: v.string(), keepToken: v.optional(v.string()) },
  handler: (ctx, { userId, salt, hash, keepToken }) => applyPassword(ctx, userId, salt, hash, keepToken),
});

async function applyPassword(ctx: MutationCtx, userId: Id<"users">, salt: string, hash: string, keepToken?: string) {
    await ctx.db.patch(userId, { salt, hash, failures: 0, lockedUntil: 0 });
    const keep = keepToken ? await sha256(keepToken) : "";
    for (const s of await ctx.db.query("sessions").withIndex("by_user", (q) => q.eq("userId", userId)).collect()) {
      if (s.tokenHash === keep) continue;
      for (const h of await ctx.db.query("hosts").withIndex("by_session", (q) => q.eq("sessionId", s._id)).collect()) await ctx.db.delete(h._id);
      await ctx.db.delete(s._id);
    }
    for (const r of await ctx.db.query("resets").withIndex("by_user", (q) => q.eq("userId", userId)).collect()) await ctx.db.delete(r._id);
    const user = await ctx.db.get(userId);
    if (user) await recordUser(ctx, user, "", "account.password");
}

const RESET_MS = 30 * 60_000;

/** A reset code for an address; false when it has no account (nothing is sent then). */
export const newReset = internalMutation({
  args: { email: v.string(), code: v.string() },
  handler: async (ctx, { email, code }) => {
    const user = await ctx.db.query("users").withIndex("by_email", (q) => q.eq("email", email)).first();
    if (!user || user.disabled) return false;
    const old = await ctx.db.query("resets").withIndex("by_user", (q) => q.eq("userId", user._id)).collect();
    // At most three codes in flight; asking again replaces the oldest.
    for (const r of old.sort((a, b) => a.expires - b.expires).slice(0, Math.max(0, old.length - 2))) await ctx.db.delete(r._id);
    await ctx.db.insert("resets", { userId: user._id, codeHash: await sha256(`${email}:${code}`), expires: Date.now() + RESET_MS });
    return true;
  },
});

export const useReset = internalMutation({
  args: { email: v.string(), code: v.string(), salt: v.string(), hash: v.string() },
  handler: async (ctx, { email, code, salt, hash }) => {
    const codeHash = await sha256(`${email}:${code}`);
    const r = await ctx.db.query("resets").withIndex("by_code", (q) => q.eq("codeHash", codeHash)).first();
    if (!r || r.expires < Date.now()) {
      // Wrong codes count like wrong passwords, so codes cannot be guessed.
      const user = await ctx.db.query("users").withIndex("by_email", (q) => q.eq("email", email)).first();
      if (user) {
        const failures = user.failures + 1;
        await ctx.db.patch(user._id, failures >= 5 ? { failures: 0, lockedUntil: Date.now() + 15 * 60_000 } : { failures });
        if (failures >= 5) for (const x of await ctx.db.query("resets").withIndex("by_user", (q) => q.eq("userId", user._id)).collect()) await ctx.db.delete(x._id);
      }
      throw new ConvexError("bad_code");
    }
    await applyPassword(ctx, r.userId, salt, hash);
  },
});
