// Organizations (teams) and what the server allows. On a community server every team
// gets the community edition: no limits and no billing.
import { ConvexError } from "convex/values";
import type { Doc, Id } from "./_generated/dataModel";
import type { MutationCtx, QueryCtx } from "./_generated/server";
import { COMMUNITY, EDITOR_ROLES, OFFLINE_GRACE_DAYS, PRINTER_IDLE_DAYS, type Plan, type Role } from "./plans";

const DAY = 86_400_000;

export interface Entitlement {
  plan: Plan;
  source: "community";
  trialEnds: number;
  trialDaysLeft: number;
  limits: Plan["limits"];
  features: Plan["features"];
}

export function entitlement(_org?: Doc<"orgs">): Entitlement {
  return { plan: COMMUNITY, source: "community", trialEnds: 0, trialDaysLeft: 0, limits: { ...COMMUNITY.limits }, features: COMMUNITY.features };
}

/** The organization an account works in, if it has one yet (queries cannot create it). */
export async function findOrg(ctx: QueryCtx, user: Doc<"users">): Promise<{ org: Doc<"orgs">; role: Role } | null> {
  if (user.orgId) {
    const org = await ctx.db.get(user.orgId);
    const m = org && (await ctx.db.query("members").withIndex("by_org_user", (q) => q.eq("orgId", org._id).eq("userId", user._id)).first());
    if (org && m) return { org, role: m.role as Role };
  }
  const m = await ctx.db.query("members").withIndex("by_user", (q) => q.eq("userId", user._id)).first();
  const org = m && (await ctx.db.get(m.orgId));
  return org && m ? { org, role: m.role as Role } : null;
}

export async function createPersonalOrg(ctx: MutationCtx, user: Doc<"users">): Promise<Doc<"orgs">> {
  const now = Date.now();
  const orgId = await ctx.db.insert("orgs", {
    name: user.email.split("@")[0].slice(0, 60) || "My labels",
    ownerId: user._id,
    created: now,
    rev: 0,
  });
  await ctx.db.insert("members", { orgId, userId: user._id, role: "owner", joined: now });
  await ctx.db.patch(user._id, { orgId });
  return (await ctx.db.get(orgId))!;
}

/** The organization an account works in, with its role; joins a pending invitation first. */
export async function ensureOrg(ctx: MutationCtx, user: Doc<"users">): Promise<{ org: Doc<"orgs">; role: Role }> {
  const found = await findOrg(ctx, user);
  if (found) {
    if (user.orgId !== found.org._id) await ctx.db.patch(user._id, { orgId: found.org._id });
    return found;
  }
  const now = Date.now();
  for (const i of await ctx.db.query("invites").withIndex("by_email", (q) => q.eq("email", user.email)).collect()) {
    const org = i.expires > now ? await ctx.db.get(i.orgId) : null;
    if (!org || org.deleting) continue;
    await ctx.db.insert("members", { orgId: org._id, userId: user._id, role: i.role, joined: now });
    await ctx.db.delete(i._id);
    await ctx.db.patch(user._id, { orgId: org._id });
    return { org, role: i.role as Role };
  }
  return { org: await createPersonalOrg(ctx, user), role: "owner" };
}

export async function entitled(ctx: MutationCtx, user: Doc<"users">) {
  const { org, role } = await ensureOrg(ctx, user);
  return { org, role, ent: entitlement(org) };
}

export async function entitledRead(ctx: QueryCtx, user: Doc<"users">) {
  const found = await findOrg(ctx, user);
  if (found) return { org: found.org, role: found.role, ent: entitlement(found.org) };
  return { org: null, role: "owner" as Role, ent: null };
}

/** Throws `plan:<feature>` when the edition lacks a feature. */
export function need(ent: Entitlement, feature: keyof Plan["features"]) {
  if (!ent.features[feature]) throw new ConvexError(`plan:${feature}`);
}

export async function members(ctx: QueryCtx, orgId: Id<"orgs">) {
  return await ctx.db.query("members").withIndex("by_org", (q) => q.eq("orgId", orgId)).collect();
}

/** Printers that printed in the last 30 days, oldest first. */
export async function activePrinters(ctx: QueryCtx, orgId: Id<"orgs">, now = Date.now()) {
  const all = await ctx.db.query("printers").withIndex("by_org", (q) => q.eq("orgId", orgId)).collect();
  return all.filter((p) => !p.released && now - p.last < PRINTER_IDLE_DAYS * DAY).sort((a, b) => a.first - b.first);
}

/** Members, devices and printers in use (never limited on a community server). */
export async function usage(ctx: QueryCtx, org: Doc<"orgs">, ent: Entitlement, now = Date.now()) {
  const people = await members(ctx, org._id);
  const editors = people.filter((m) => EDITOR_ROLES.includes(m.role as Role)).length;
  const printers = await activePrinters(ctx, org._id, now);
  let devices = 0;
  for (const m of people) {
    const sessions = await ctx.db.query("sessions").withIndex("by_user", (q) => q.eq("userId", m.userId)).collect();
    devices += sessions.filter((s) => now - (s.seen ?? s.created) < 30 * DAY).length;
  }
  return {
    printers: {
      used: printers.length,
      limit: ent.limits.printers,
      list: printers.map((p) => ({ key: p.key, name: p.name, kind: p.kind, last: p.last, locked: false })),
    },
    editors: { used: editors, limit: ent.limits.editors },
    printOnly: people.length - editors,
    devices: { used: devices, limit: ent.limits.devices, flagged: false },
  };
}

export function grace(now = Date.now()) {
  return now + OFFLINE_GRACE_DAYS * DAY;
}

export const ROLE_NAMES: Record<Role, string> = { owner: "Owner", admin: "Admin", editor: "Editor", print: "Print-only" };
