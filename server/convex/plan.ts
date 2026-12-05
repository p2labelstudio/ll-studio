// What the apps may do on this server, and the printers in use. A community server has
// no limits: `status` answers in the same shape as LL Studio Cloud so the apps need no
// special case, with `edition: "community"` and nothing to buy.
import { ConvexError, v } from "convex/values";
import { mutation, query } from "./_generated/server";
import { session } from "./lib";
import { record, recordBy } from "./ext";
import { entitled, entitledRead, grace, usage } from "./orgs";
import { CAN, catalogue, type Role } from "./plans";
import { emailConfigured } from "./emailConfig";

export const EDITION = "community";

export const status = mutation({
  args: { token: v.string() },
  handler: async (ctx, { token }) => {
    const { user, session: me } = await session(ctx, token);
    const now = Date.now();
    if (now - (me.seen ?? 0) > 60_000) await ctx.db.patch(me._id, { seen: now });
    const { org, role, ent } = await entitled(ctx, user);
    let lanKey = user.lanKey;
    if (!lanKey) {
      lanKey = [...crypto.getRandomValues(new Uint8Array(32))].map((b) => b.toString(16).padStart(2, "0")).join("");
      await ctx.db.patch(user._id, { lanKey });
    }
    const orgs = [];
    for (const m of await ctx.db.query("members").withIndex("by_user", (q) => q.eq("userId", user._id)).collect()) {
      const o = await ctx.db.get(m.orgId);
      if (o) orgs.push({ id: o._id, name: o.name, role: m.role, current: o._id === org._id });
    }
    return {
      edition: EDITION,
      email: user.email,
      org: { id: org._id, name: org.name, personal: org.ownerId === user._id && orgs.length <= 1 },
      orgs,
      role,
      can: {
        design: CAN.design(role),
        manageMembers: CAN.manageMembers(role),
        billing: false,
        audit: false,
      },
      plan: { id: ent.plan.id, name: ent.plan.name },
      source: ent.source,
      trialEnds: 0,
      trialDaysLeft: 0,
      billing: { status: null, interval: null, paidUntil: null },
      limits: ent.limits,
      features: ent.features,
      usage: await usage(ctx, org, ent, now),
      checked: now,
      validUntil: grace(now),
      device: me._id,
      lanKey,
      platformAdmin: false,
      server: { email: emailConfigured() },
    };
  },
});

const printer = v.object({ key: v.string(), name: v.string(), kind: v.string() });

/** Asked before each print. Always allowed on a community server; notes the printer as in use. */
export const print = mutation({
  args: {
    token: v.string(),
    printer,
    label: v.string(),
    labels: v.number(),
    copies: v.number(),
    via: v.optional(v.string()),
  },
  handler: async (ctx, args) => {
    const { user, session: me } = await session(ctx, args.token);
    const { org } = await entitled(ctx, user);
    const now = Date.now();
    const key = args.printer.key.trim().toLowerCase().slice(0, 200);
    if (!key) throw new ConvexError("bad_printer");
    const known = await ctx.db.query("printers").withIndex("by_org_key", (q) => q.eq("orgId", org._id).eq("key", key)).first();
    const fields = { name: args.printer.name.slice(0, 120), kind: args.printer.kind.slice(0, 20), last: now, released: undefined, releasedAt: undefined };
    if (known) await ctx.db.patch(known._id, fields);
    else await ctx.db.insert("printers", { orgId: org._id, key, first: now, ...fields });
    await record(ctx, {
      orgId: org._id, userId: user._id, email: user.email, device: me.device, action: "print",
      target: args.label.slice(0, 120),
      detail: `${Math.max(0, Math.floor(args.labels))} label(s) × ${Math.max(1, Math.floor(args.copies))} on ${fields.name}`,
    });
    return { ok: true, used: 0, limit: null };
  },
});

/** Takes a printer off the in-use list (owners). */
export const releasePrinter = mutation({
  args: { token: v.string(), key: v.string() },
  handler: async (ctx, { token, key }) => {
    const { user } = await session(ctx, token);
    const { org, role } = await entitled(ctx, user);
    if (!CAN.manageMembers(role as Role) && org.ownerId !== user._id) throw new ConvexError("role");
    const p = await ctx.db.query("printers").withIndex("by_org_key", (q) => q.eq("orgId", org._id).eq("key", key.toLowerCase())).first();
    if (!p || p.released) return;
    await ctx.db.patch(p._id, { released: true, releasedAt: Date.now() });
    await recordBy(ctx, token, "printer.release", p.name, p.kind);
  },
});

export const plans = query({ args: {}, handler: () => catalogue() });

export const peek = query({
  args: { token: v.string() },
  handler: async (ctx, { token }) => {
    const { user } = await session(ctx, token);
    const { org, ent, role } = await entitledRead(ctx, user);
    return org && ent ? { plan: ent.plan.id, source: ent.source, trialDaysLeft: 0, role } : null;
  },
});
