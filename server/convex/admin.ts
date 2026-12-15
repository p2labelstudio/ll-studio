// Tools for the person running the server, from the command line only (internal
// functions), for example:
//   npx convex run admin:accounts
//   npx convex run admin:setDisabled '{"email":"…","disabled":true}'
//   npx convex run admin:addToTeam '{"email":"…","teamOf":"owner@…","role":"editor"}'
//   npx convex run auth:setPasswordAdmin '{"email":"…","password":"…"}'
//   npx convex run auth:createAccount '{"email":"…","password":"…"}'
//   npx convex run admin:publishRelease '{"version":"…","windowsUrl":"…","androidUrl":"…","notes":"…"}'
import { bringing } from "./workspace";
import { ConvexError, v } from "convex/values";
import { internalMutation, internalQuery } from "./_generated/server";
import { findOrg } from "./orgs";

const byEmail = (email: string) => email.trim().toLowerCase();

/** Every account on the server, with its team and devices. */
export const accounts = internalQuery({
  args: {},
  handler: async (ctx) => {
    const out = [];
    for (const u of await ctx.db.query("users").collect()) {
      const found = await findOrg(ctx, u);
      const devices = (await ctx.db.query("sessions").withIndex("by_user", (q) => q.eq("userId", u._id)).collect()).map((s) => s.device);
      out.push({ email: u.email, created: new Date(u.created).toISOString(), team: found?.org.name ?? null, role: found?.role ?? null, devices, disabled: !!u.disabled });
    }
    return out;
  },
});

/** Suspends an account (it is signed out everywhere) or lets it back in. */
export const setDisabled = internalMutation({
  args: { email: v.string(), disabled: v.boolean() },
  handler: async (ctx, { email, disabled }) => {
    const user = await ctx.db.query("users").withIndex("by_email", (q) => q.eq("email", byEmail(email))).first();
    if (!user) throw new ConvexError("not_found");
    await ctx.db.patch(user._id, { disabled });
    if (disabled) {
      for (const s of await ctx.db.query("sessions").withIndex("by_user", (q) => q.eq("userId", user._id)).collect()) await ctx.db.delete(s._id);
      for (const h of await ctx.db.query("hosts").withIndex("by_user", (q) => q.eq("userId", user._id)).collect()) await ctx.db.delete(h._id);
    }
    return { ok: true };
  },
});

/** Puts an account into the team another account works in (as an accepted invitation would). */
export const addToTeam = internalMutation({
  args: { email: v.string(), teamOf: v.string(), role: v.optional(v.string()) },
  handler: async (ctx, { email, teamOf, role }) => {
    const r = role ?? "editor";
    if (!["owner", "editor"].includes(r)) throw new ConvexError("bad_role");
    const user = await ctx.db.query("users").withIndex("by_email", (q) => q.eq("email", byEmail(email))).first();
    const lead = await ctx.db.query("users").withIndex("by_email", (q) => q.eq("email", byEmail(teamOf))).first();
    const team = lead && (await findOrg(ctx, lead));
    if (!user || !team) throw new ConvexError("not_found");
    const m = await ctx.db.query("members").withIndex("by_org_user", (q) => q.eq("orgId", team.org._id).eq("userId", user._id)).first();
    if (m) await ctx.db.patch(m._id, { role: r });
    else await ctx.db.insert("members", { orgId: team.org._id, userId: user._id, role: r, joined: Date.now(), bring: await bringing(ctx, user) });
    await ctx.db.patch(user._id, { orgId: team.org._id });
    return { ok: true, team: team.org.name };
  },
});

export const publishRelease = internalMutation({
  args: { version: v.string(), windowsUrl: v.string(), androidUrl: v.string(), notes: v.string() },
  handler: async (ctx, args) => {
    await ctx.db.insert("releases", { ...args, published: Date.now() });
  },
});

/** Daily: removes expired invitations, reset codes and finished relay jobs. */
export const prune = internalMutation({
  args: {},
  handler: async (ctx) => {
    const now = Date.now();
    let removed = 0;
    for (const i of await ctx.db.query("invites").collect()) {
      if (i.expires < now) {
        await ctx.db.delete(i._id);
        removed += 1;
      }
    }
    for (const r of await ctx.db.query("resets").collect()) {
      if (r.expires < now) {
        await ctx.db.delete(r._id);
        removed += 1;
      }
    }
    const old = (await ctx.db.query("jobs").take(2000)).filter((j) => j.status !== "queued" && j.status !== "printing" && now - j.updated > 7 * 86_400_000);
    for (const j of old) {
      if (j.storageId) await ctx.storage.delete(j.storageId);
      await ctx.db.delete(j._id);
      removed += 1;
    }
    return { removed };
  },
});
