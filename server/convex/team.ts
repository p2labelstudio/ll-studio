// Members of an organization: invite by code, roles, removal, leaving and handing over.
import { ConvexError, v } from "convex/values";
import type { Doc, Id } from "./_generated/dataModel";
import { internal } from "./_generated/api";
import { mutation, query } from "./_generated/server";
import type { MutationCtx } from "./_generated/server";
import { session, sha256 } from "./lib";
import { recordBy } from "./ext";
import { createPersonalOrg, entitled, entitledRead, entitlement, members, type Entitlement } from "./orgs";
import { bringing } from "./workspace";
import { CAN, EDITOR_ROLES, ROLES, type Role } from "./plans";

const INVITE_DAYS = 14;
const MAX_MEMBERS = 500;

/** Invite codes: 10 letters and digits without look-alikes, easy to read out or type. */
function code(): string {
  const alphabet = "ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
  const bytes = crypto.getRandomValues(new Uint8Array(10));
  return [...bytes].map((b) => alphabet[b % alphabet.length]).join("");
}

/** Where invitations link to: INVITE_LINK_BASE when set (a page that opens the app), else none. */
function inviteLink(c: string): string {
  const base = (process.env.INVITE_LINK_BASE ?? "").replace(/\/$/, "");
  return base ? `${base}/join?code=${c}` : "";
}

/** The roles a community server offers: the owner and editors. */
function rolesFor(_ent: Entitlement): Role[] {
  return ROLES;
}

async function editorSeatsLeft(ctx: MutationCtx, org: Doc<"orgs">, ent: Entitlement, pendingToo: boolean) {
  if (ent.limits.editors === null) return Infinity;
  const people = await members(ctx, org._id);
  let used = people.filter((m) => EDITOR_ROLES.includes(m.role as Role)).length;
  if (pendingToo) {
    const invites = await ctx.db.query("invites").withIndex("by_org", (q) => q.eq("orgId", org._id)).collect();
    used += invites.filter((i) => i.expires > Date.now() && EDITOR_ROLES.includes(i.role as Role)).length;
  }
  return ent.limits.editors - used;
}

async function manager(ctx: MutationCtx, token: string) {
  const { user } = await session(ctx, token);
  const found = await entitled(ctx, user);
  if (!CAN.manageMembers(found.role)) throw new ConvexError("role");
  return { user, ...found };
}

/** The organization's people and open invitations. */
export const get = query({
  args: { token: v.string() },
  handler: async (ctx, { token }) => {
    const { user } = await session(ctx, token);
    const { org, role, ent } = await entitledRead(ctx, user);
    if (!org || !ent) return null;
    const people = [];
    for (const m of await members(ctx, org._id)) {
      const u = await ctx.db.get(m.userId);
      if (u) people.push({ id: u._id, email: u.email, role: m.role, joined: m.joined, you: u._id === user._id });
    }
    people.sort((a, b) => ROLES.indexOf(a.role as Role) - ROLES.indexOf(b.role as Role) || a.email.localeCompare(b.email));
    const manage = CAN.manageMembers(role);
    const invites = manage
      ? (await ctx.db.query("invites").withIndex("by_org", (q) => q.eq("orgId", org._id)).collect())
          .filter((i) => i.expires > Date.now())
          .map((i) => ({ id: i._id, email: i.email, role: i.role, expires: i.expires }))
      : [];
    return {
      org: { id: org._id, name: org.name },
      role,
      members: people,
      invites,
      roles: rolesFor(ent),
      editors: { used: people.filter((p) => EDITOR_ROLES.includes(p.role as Role)).length, limit: ent.limits.editors },
      canManage: manage && ent.features.roles !== "none",
    };
  },
});

/**
 * Invites someone by email. Returns the code (and a link when INVITE_LINK_BASE is set) for
 * the app to show; the invitation is also emailed when the server has email set up.
 */
export const invite = mutation({
  args: { token: v.string(), email: v.string(), role: v.string() },
  handler: async (ctx, args) => {
    const { user, org, ent } = await manager(ctx, args.token);
    const email = args.email.trim().toLowerCase();
    if (!/^[^@\s]+@[^@\s]+\.[^@\s]+$/.test(email) || email.length > 200) throw new ConvexError("bad_email");
    const role = args.role as Role;
    if (ent.features.roles === "none") throw new ConvexError("plan:roles");
    if (role === "owner" || !rolesFor(ent).includes(role)) throw new ConvexError("bad_role");
    if (EDITOR_ROLES.includes(role) && (await editorSeatsLeft(ctx, org, ent, true)) <= 0) throw new ConvexError("limit:editors");
    if ((await members(ctx, org._id)).length >= MAX_MEMBERS) throw new ConvexError("too_many");
    for (const m of await members(ctx, org._id)) {
      const u = await ctx.db.get(m.userId);
      if (u?.email === email) throw new ConvexError("already_member");
    }
    // A new invite to the same address replaces the old one.
    for (const i of await ctx.db.query("invites").withIndex("by_org", (q) => q.eq("orgId", org._id)).collect()) {
      if (i.email === email) await ctx.db.delete(i._id);
    }
    const c = code();
    const now = Date.now();
    const expires = now + INVITE_DAYS * 86_400_000;
    await ctx.db.insert("invites", { orgId: org._id, email, role, codeHash: await sha256(c), by: user._id, created: now, expires });
    await recordBy(ctx, args.token, "team.invite", email, role);
    await ctx.scheduler.runAfter(0, internal.email.send, {
      to: email,
      subject: `${user.email} invited you to ${org.name} on LL Studio`,
      text:
        `${user.email} invited you to the team "${org.name}" on their LL Studio server.

` +
        `Sign in to that server in LL Studio with this address, then enter the code ${c}` +
        (inviteLink(c) ? ` or open ${inviteLink(c)}` : "") +
        `.

The code works for ${INVITE_DAYS} days.`,
    });
    return { code: c, link: inviteLink(c), expires, email, role };
  },
});

export const revoke = mutation({
  args: { token: v.string(), id: v.string() },
  handler: async (ctx, { token, id }) => {
    const { org } = await manager(ctx, token);
    const inviteId = ctx.db.normalizeId("invites", id);
    const i = inviteId && (await ctx.db.get(inviteId));
    if (i && i.orgId === org._id) {
      await ctx.db.delete(i._id);
      await recordBy(ctx, token, "team.revoke", i.email, i.role);
    }
  },
});

/** Accepts an invitation: the account joins the organization and works in it from now on. */
export const join = mutation({
  args: { token: v.string(), code: v.string() },
  handler: async (ctx, args) => {
    const { user } = await session(ctx, args.token);
    const codeHash = await sha256(args.code.trim().toUpperCase());
    const i = await ctx.db.query("invites").withIndex("by_code", (q) => q.eq("codeHash", codeHash)).first();
    if (!i || i.expires < Date.now()) throw new ConvexError("bad_code");
    // The code works only for the address it was sent to, so a forwarded link is useless.
    if (i.email !== user.email) throw new ConvexError("wrong_account");
    const org = await ctx.db.get(i.orgId);
    if (!org || org.deleting) throw new ConvexError("bad_code");
    const existing = await ctx.db.query("members").withIndex("by_org_user", (q) => q.eq("orgId", org._id).eq("userId", user._id)).first();
    if (!existing) {
      const ent = entitlement(org);
      if (EDITOR_ROLES.includes(i.role as Role) && (await editorSeatsLeft(ctx, org, ent, false)) <= 0) throw new ConvexError("limit:editors");
      await ctx.db.insert("members", { orgId: org._id, userId: user._id, role: i.role, joined: Date.now(), bring: await bringing(ctx, user) });
    }
    await ctx.db.delete(i._id);
    await ctx.db.patch(user._id, { orgId: org._id });
    await recordBy(ctx, args.token, "team.join", org.name, existing?.role ?? i.role);
    return { org: { id: org._id, name: org.name }, role: existing?.role ?? i.role };
  },
});

async function target(ctx: MutationCtx, orgId: Id<"orgs">, userId: string) {
  const id = ctx.db.normalizeId("users", userId);
  const m = id && (await ctx.db.query("members").withIndex("by_org_user", (q) => q.eq("orgId", orgId).eq("userId", id)).first());
  if (!m) throw new ConvexError("not_member");
  return m;
}

/** Back to the account's own organization (after leaving or being removed). */
async function homeAfterLeaving(ctx: MutationCtx, userId: Id<"users">, left: Id<"orgs">) {
  const user = await ctx.db.get(userId);
  if (!user) return;
  const rest = (await ctx.db.query("members").withIndex("by_user", (q) => q.eq("userId", userId)).collect()).filter((m) => m.orgId !== left);
  if (rest.length) await ctx.db.patch(userId, { orgId: rest[0].orgId });
  else await createPersonalOrg(ctx, user);
}

export const setRole = mutation({
  args: { token: v.string(), userId: v.string(), role: v.string() },
  handler: async (ctx, args) => {
    const { user, org, role: mine, ent } = await manager(ctx, args.token);
    const m = await target(ctx, org._id, args.userId);
    const role = args.role as Role;
    if (role === "owner" || !rolesFor(ent).includes(role)) throw new ConvexError("bad_role");
    if (m.role === "owner") throw new ConvexError("role");
    // Admins manage editors and print-only members; only the owner changes admins.
    if (mine !== "owner" && (m.role === "admin" || role === "admin")) throw new ConvexError("role");
    if (m.userId === user._id) throw new ConvexError("role");
    if (EDITOR_ROLES.includes(role) && !EDITOR_ROLES.includes(m.role as Role) && (await editorSeatsLeft(ctx, org, ent, false)) <= 0) {
      throw new ConvexError("limit:editors");
    }
    await ctx.db.patch(m._id, { role });
    await recordBy(ctx, args.token, "team.role", (await ctx.db.get(m.userId))?.email ?? "", `${m.role} → ${role}`);
  },
});

export const remove = mutation({
  args: { token: v.string(), userId: v.string() },
  handler: async (ctx, args) => {
    const { user, org, role: mine } = await manager(ctx, args.token);
    const m = await target(ctx, org._id, args.userId);
    if (m.role === "owner" || m.userId === user._id) throw new ConvexError("role");
    if (mine !== "owner" && m.role === "admin") throw new ConvexError("role");
    await recordBy(ctx, args.token, "team.remove", (await ctx.db.get(m.userId))?.email ?? "", m.role);
    await ctx.db.delete(m._id);
    // Their devices stop offering printers to this organization's other devices.
    await homeAfterLeaving(ctx, m.userId, org._id);
  },
});

export const leave = mutation({
  args: { token: v.string() },
  handler: async (ctx, { token }) => {
    const { user } = await session(ctx, token);
    const { org, role } = await entitled(ctx, user);
    if (role === "owner") throw new ConvexError("owner_cannot_leave");
    const m = await target(ctx, org._id, user._id);
    await recordBy(ctx, token, "team.leave", org.name, m.role);
    await ctx.db.delete(m._id);
    await homeAfterLeaving(ctx, user._id, org._id);
  },
});

/** The owner hands the organization (and its billing) to another member, who becomes owner. */
export const transfer = mutation({
  args: { token: v.string(), userId: v.string() },
  handler: async (ctx, args) => {
    const { user } = await session(ctx, args.token);
    const { org, role, ent } = await entitled(ctx, user);
    if (role !== "owner") throw new ConvexError("role");
    const m = await target(ctx, org._id, args.userId);
    if (m.userId === user._id) return;
    const me = await target(ctx, org._id, user._id);
    await ctx.db.patch(m._id, { role: "owner" });
    // The old owner stays as admin where the plan has admins, else as editor.
    await ctx.db.patch(me._id, { role: rolesFor(ent).includes("admin") ? "admin" : "editor" });
    await ctx.db.patch(org._id, { ownerId: m.userId });
    await recordBy(ctx, args.token, "team.transfer", (await ctx.db.get(m.userId))?.email ?? "");
  },
});

/** Works in another organization the account belongs to. */
export const switchTo = mutation({
  args: { token: v.string(), orgId: v.string() },
  handler: async (ctx, args) => {
    const { user } = await session(ctx, args.token);
    const id = ctx.db.normalizeId("orgs", args.orgId);
    const m = id && (await ctx.db.query("members").withIndex("by_org_user", (q) => q.eq("orgId", id).eq("userId", user._id)).first());
    if (!m) throw new ConvexError("not_member");
    if (user.orgId !== m.orgId) {
      await ctx.db.patch(user._id, { orgId: m.orgId });
      await recordBy(ctx, args.token, "team.switch", (await ctx.db.get(m.orgId))?.name ?? "");
    }
  },
});

export const rename = mutation({
  args: { token: v.string(), name: v.string() },
  handler: async (ctx, args) => {
    const { org } = await manager(ctx, args.token);
    const name = args.name.trim().slice(0, 60);
    if (name && name !== org.name) {
      await ctx.db.patch(org._id, { name });
      await recordBy(ctx, args.token, "team.rename", name, org.name);
    }
  },
});
