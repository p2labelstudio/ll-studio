// The team's workspace: labels, saved printers and data files belong to the organization,
// and everyone in it sees them unless an owner or admin restricts one. Theme, language and
// print history stay with the person (sync.ts).
//
// An app syncs with `open`, then `push` and `pull`, using the organization's own revision
// numbers. `scope` in the answers changes when the account works in another organization or
// gets another role: the app then starts again from revision 0 and drops what it no longer
// gets. Apps from before this keep using sync.ts, which passes their changes on here
// (`passOn`) and gets changes from here (`mirror`).
import { ConvexError, v } from "convex/values";
import { internal } from "./_generated/api";
import type { Doc, Id } from "./_generated/dataModel";
import { internalAction, internalMutation, internalQuery, mutation, query } from "./_generated/server";
import type { MutationCtx, QueryCtx } from "./_generated/server";
import { session } from "./lib";
import { docName, recordBy, recordDocs } from "./ext";
import { entitled, entitledRead, members, type Entitlement } from "./orgs";
import { CAN, type Role } from "./plans";

/** What an organization shares. "device" rows only hold who may use a device's printer. */
export const SHARED_KINDS = ["template", "printer", "data"] as const;
const DEVICE = "device";
const MAX_BODY = 800_000;
const MAX_FILE = 30 * 1024 * 1024;
/** A safety cap on labels per organization, on plans without a limit. */
const MAX_TEMPLATES = 5000;
/** Deleted items can be restored for this long. */
export const TRASH_DAYS = 30;
/** Documents moved into the workspace per call of `open`. */
const MOVE = 50;

export const isShared = (kind: string) => (SHARED_KINDS as readonly string[]).includes(kind);
export const kindOf = (d: Doc<"orgdocs">) => d.kind ?? "template";
const manages = (role: Role) => role === "owner" || role === "admin";

/** Whether a member may see and use an item: everyone, unless it is restricted. */
export function allowed(d: { access?: string[] }, role: Role, userId: string): boolean {
  return !d.access || manages(role) || d.access.includes(userId);
}

/** Deletes a stored file once no document uses it (a label's file can be in both tables). */
export async function dropFile(ctx: MutationCtx, id: Id<"_storage"> | undefined) {
  if (!id) return;
  if (await ctx.db.query("docs").withIndex("by_storage", (q) => q.eq("storageId", id)).first()) return;
  if (await ctx.db.query("orgdocs").withIndex("by_storage", (q) => q.eq("storageId", id)).first()) return;
  await ctx.storage.delete(id);
}

export async function findDoc(ctx: QueryCtx, orgId: Id<"orgs">, kind: string, docId: string) {
  const rows = await ctx.db.query("orgdocs").withIndex("by_org_doc", (q) => q.eq("orgId", orgId).eq("docId", docId)).collect();
  return rows.find((d) => kindOf(d) === kind) ?? null;
}

async function nextRev(ctx: MutationCtx, orgId: Id<"orgs">): Promise<number> {
  const org = (await ctx.db.get(orgId))!;
  await ctx.db.patch(orgId, { rev: org.rev + 1 });
  return org.rev + 1;
}

/**
 * Brings a change to the copies that apps from before the workspace sync from (docs), for
 * the members who had one. `except` wrote it there itself.
 */
async function mirror(ctx: MutationCtx, orgId: Id<"orgs">, d: Doc<"orgdocs">, except?: Id<"users">) {
  const copies = await ctx.db.query("docs").withIndex("by_kind_doc", (q) => q.eq("kind", kindOf(d)).eq("docId", d.docId)).collect();
  for (const copy of copies) {
    if (copy.userId === except) continue;
    const u = await ctx.db.get(copy.userId);
    const m = u && u.orgId === orgId && (await ctx.db.query("members").withIndex("by_org_user", (q) => q.eq("orgId", orgId).eq("userId", u._id)).first());
    if (!u || !m) continue;
    const gone = d.deleted || !allowed(d, m.role as Role, u._id);
    if (gone && copy.deleted) continue;
    const rev = u.rev + 1;
    const storageId = gone ? undefined : d.storageId;
    await ctx.db.patch(u._id, { rev });
    await ctx.db.patch(copy._id, {
      rev,
      updated: d.updated,
      deleted: gone,
      keep: undefined,
      body: gone ? undefined : d.body,
      storageId,
      size: gone ? 0 : d.size,
    });
    if (copy.storageId !== storageId) await dropFile(ctx, copy.storageId);
  }
}

export interface Change {
  kind: string;
  id: string;
  updated: number;
  deleted: boolean;
  keep?: boolean;
  body?: string;
  storageId?: Id<"_storage">;
  base?: number;
}
export interface Who {
  org: Doc<"orgs">;
  role: Role;
  ent: Entitlement;
  user: Doc<"users">;
}

/** Whether this member may change the workspace on this plan: "ok", "plan" or "role". */
async function mayWrite(ctx: QueryCtx, w: Who): Promise<"ok" | "plan" | "role"> {
  if (!w.ent.features.sync) return "plan";
  if (!CAN.design(w.role)) return "role";
  if (w.ent.features.sharedLibrary || w.role === "owner") return "ok";
  return (await members(ctx, w.org._id)).length > 1 ? "plan" : "ok";
}

/**
 * Stores one change. Answers ok, stale (the workspace has a newer one), conflict (changed by
 * someone else since `base`), hidden (restricted: the app drops its copy), role, plan,
 * limit, too_large or invalid. An upload that is not kept is deleted.
 */
export async function put(ctx: MutationCtx, w: Who, c: Change, fromOldApp = false): Promise<{ status: string; rev: number; changed?: { kind: string; name: string; deleted: boolean } }> {
  const refuse = async (status: string, rev = 0) => {
    await dropFile(ctx, c.storageId);
    return { status, rev };
  };
  if (!isShared(c.kind) || !c.id || c.id.length > 120) return refuse("invalid");
  const may = await mayWrite(ctx, w);
  if (may !== "ok") return refuse(may);
  const stored = c.storageId ? await ctx.db.system.get(c.storageId) : null;
  const size = stored?.size ?? c.body?.length ?? 0;
  if ((c.body?.length ?? 0) > MAX_BODY || size > MAX_FILE) return refuse("too_large");
  const old = await findDoc(ctx, w.org._id, c.kind, c.id);
  if (old && !allowed(old, w.role, w.user._id)) return refuse("hidden");
  if (!old && c.deleted) return refuse("ok");
  if (old) {
    // The same change again (another device, or a sign-in that sends everything).
    if (old.updated === c.updated && old.deleted === c.deleted) return refuse("ok", old.rev);
    if (c.base !== undefined && old.rev > c.base && !old.deleted) return refuse("conflict", old.rev);
    // A deletion must be newer than what it deletes: an app can repeat an old one.
    if (old.updated > c.updated || (c.deleted && old.updated === c.updated)) return refuse("stale", old.rev);
  }
  if (c.kind === "template" && !c.deleted && (!old || old.deleted)) {
    const max = w.ent.limits.templates ?? MAX_TEMPLATES;
    const labels = await ctx.db.query("orgdocs").withIndex("by_org_kind", (q) => q.eq("orgId", w.org._id).eq("kind", "template").eq("deleted", false)).take(max);
    if (labels.length >= max) return refuse("limit");
  }
  const rev = await nextRev(ctx, w.org._id);
  const name = c.deleted ? (old?.name ?? docName(old?.body, c.id)) : docName(c.body, old?.name ?? c.id);
  let id: Id<"orgdocs">;
  if (old && c.deleted) {
    // Kept in the trash (body and file stay) until `purge`.
    id = old._id;
    await ctx.db.patch(id, { kind: c.kind, rev, updated: c.updated, deleted: true, keep: c.keep || undefined, name, by: w.user.email, deletedAt: Date.now() });
    await dropFile(ctx, c.storageId);
  } else {
    const fields = {
      kind: c.kind, rev, updated: c.updated, deleted: false, keep: undefined, deletedAt: undefined,
      body: c.body, storageId: c.storageId, size, name, by: w.user.email,
    };
    if (old) await ctx.db.patch(old._id, fields);
    id = old ? old._id : await ctx.db.insert("orgdocs", { orgId: w.org._id, docId: c.id, ...fields });
    if (old?.storageId !== c.storageId) await dropFile(ctx, old?.storageId);
    if (c.storageId) await ctx.scheduler.runAfter(0, internal.workspace.describe, { id });
  }
  await mirror(ctx, w.org._id, (await ctx.db.get(id))!, fromOldApp ? w.user._id : undefined);
  return { status: "ok", rev, changed: { kind: c.kind, name, deleted: c.deleted } };
}

/** Changes from an app that still syncs through sync.ts, once the account is in the workspace. */
export async function passOn(ctx: MutationCtx, w: Who, changes: Change[]) {
  if (!w.user.pooled) return; // `open` moves them all.
  for (const c of changes) if (isShared(c.kind)) await put(ctx, w, c, true);
}

/** For a new member: their own organization, whose items they bring along (see `open`). */
export async function bringing(ctx: QueryCtx, user: Doc<"users">): Promise<{ from: Id<"orgs">; rev: number } | undefined> {
  const own = user.orgId && (await ctx.db.get(user.orgId));
  if (!own || own.ownerId !== user._id || (await members(ctx, own._id)).length !== 1) return undefined;
  return { from: own._id, rev: 0 };
}

/** Copies one document into the workspace as it is, unless a newer one is there. */
async function adopt(ctx: MutationCtx, orgId: Id<"orgs">, d: { kind: string; docId: string; updated: number; body?: string; storageId?: Id<"_storage">; size: number; name?: string; by: string }) {
  const old = await findDoc(ctx, orgId, d.kind, d.docId);
  if (old && old.updated >= d.updated) return;
  const rev = await nextRev(ctx, orgId);
  const fields = {
    kind: d.kind, rev, updated: d.updated, deleted: false, keep: undefined, deletedAt: undefined,
    body: d.body, storageId: d.storageId, size: d.size, name: d.name ?? docName(d.body, d.docId), by: d.by,
  };
  if (old) await ctx.db.patch(old._id, fields);
  const id = old ? old._id : await ctx.db.insert("orgdocs", { orgId, docId: d.docId, ...fields });
  if (old?.storageId !== d.storageId) await dropFile(ctx, old?.storageId);
  if (d.storageId) await ctx.scheduler.runAfter(0, internal.workspace.describe, { id });
}

/** Moves some of a member's items in; true while there may be more. */
async function moveIn(ctx: MutationCtx, orgId: Id<"orgs">, m: Doc<"members">): Promise<boolean> {
  const user = await ctx.db.get(m.userId);
  if (!user || user.orgId !== orgId) return false;
  // What the account synced before organizations owned it.
  if (!user.pooled) {
    const rows = await ctx.db.query("docs").withIndex("by_user_rev", (q) => q.eq("userId", user._id).gt("rev", user.poolRev ?? 0)).take(MOVE);
    for (const d of rows) {
      if (isShared(d.kind) && !d.deleted) await adopt(ctx, orgId, { ...d, by: user.email });
    }
    const done = rows.length < MOVE;
    await ctx.db.patch(user._id, done ? { pooled: true, poolRev: undefined } : { poolRev: rows[rows.length - 1].rev });
    if (!done) return true;
  }
  // What a new member had in their own organization.
  if (m.bring) {
    const { from, rev } = m.bring;
    const rows = await ctx.db.query("orgdocs").withIndex("by_org_rev", (q) => q.eq("orgId", from).gt("rev", rev)).take(MOVE);
    for (const d of rows) {
      if (isShared(kindOf(d)) && !d.deleted) await adopt(ctx, orgId, { ...d, kind: kindOf(d), by: d.by ?? user.email });
    }
    const done = rows.length < MOVE;
    await ctx.db.patch(m._id, { bring: done ? undefined : { from, rev: rows[rows.length - 1].rev } });
    if (!done) return true;
  }
  return false;
}

const scopeOf = (org: Doc<"orgs">, role: Role) => `${org._id}:${role}`;

/**
 * First call of every sync: which workspace this is. Also moves in what members synced
 * before (a bit per call: call again while `more`).
 */
export const open = mutation({
  args: { token: v.string() },
  handler: async (ctx, { token }) => {
    const { user } = await session(ctx, token);
    const { org, role } = await entitled(ctx, user);
    const people = await members(ctx, org._id);
    // Labels of the old shared library have no kind; items are found by kind now.
    const older = await ctx.db.query("orgdocs").withIndex("by_org_kind", (q) => q.eq("orgId", org._id).eq("kind", undefined)).take(MOVE);
    for (const d of older) await ctx.db.patch(d._id, { kind: "template", name: d.name ?? docName(d.body, d.docId) });
    let more = older.length === MOVE;
    for (const m of people) {
      if (more) break;
      more = await moveIn(ctx, org._id, m);
    }
    return { accountId: user._id, org: org._id, name: org.name, scope: scopeOf(org, role), team: people.length > 1, role, more };
  },
});

/** Changes after `cursor`, oldest first; a restricted item arrives as `gone`. */
export const pull = query({
  args: { token: v.string(), cursor: v.number(), limit: v.optional(v.number()) },
  handler: async (ctx, { token, cursor, limit }) => {
    const { user } = await session(ctx, token);
    const { org, role } = await entitledRead(ctx, user);
    if (!org) return { docs: [], cursor, more: false, scope: "" };
    const n = Math.min(Math.max(limit ?? 50, 1), 100);
    const rows = await ctx.db.query("orgdocs").withIndex("by_org_rev", (q) => q.eq("orgId", org._id).gt("rev", cursor)).take(n + 1);
    const page = rows.slice(0, n);
    const docs = [];
    for (const d of page) {
      if (!isShared(kindOf(d))) continue;
      const gone = !allowed(d, role, user._id);
      const there = !d.deleted && !gone;
      docs.push({
        kind: kindOf(d),
        id: d.docId,
        rev: d.rev,
        updated: d.updated,
        deleted: !there,
        // Taken out of the cloud: the person who did it keeps it on their own devices.
        keep: d.deleted && !gone && !!d.keep && d.by === user.email,
        gone,
        body: there ? (d.body ?? null) : null,
        url: there && d.storageId ? await ctx.storage.getUrl(d.storageId) : null,
        size: there ? d.size : 0,
        by: there ? (d.by ?? null) : null,
      });
    }
    return { docs, cursor: page.length ? page[page.length - 1].rev : cursor, more: rows.length > n, scope: scopeOf(org, role) };
  },
});

const change = v.object({
  kind: v.string(),
  id: v.string(),
  updated: v.number(),
  deleted: v.boolean(),
  keep: v.optional(v.boolean()),
  body: v.optional(v.string()),
  storageId: v.optional(v.id("_storage")),
  base: v.optional(v.number()),
});

/** Stores changes; `scope` is the workspace the app means (it can change between calls). */
export const push = mutation({
  args: { token: v.string(), scope: v.string(), docs: v.array(change) },
  handler: async (ctx, { token, scope, docs }) => {
    const { user } = await session(ctx, token);
    const w = { user, ...(await entitled(ctx, user)) };
    if (docs.length > 50) throw new ConvexError("too_many");
    if (scope !== scopeOf(w.org, w.role)) throw new ConvexError("scope");
    const results = [];
    const changed = [];
    for (const c of docs) {
      const r = await put(ctx, w, c);
      results.push({ kind: c.kind, id: c.id, status: r.status, rev: r.rev });
      if (r.changed) changed.push(r.changed);
    }
    await recordDocs(ctx, token, "doc", changed);
    return { results };
  },
});

// ---------------- printers on other devices (relay.ts) ----------------

/** Names one printer of one person's device, for its access rule. */
const deviceKey = (userId: string, device: string, printer: string) => `${userId}/${device}/${printer}`.slice(0, 400);

/**
 * Which of the team's device printers this member may use: restricted ones are found by
 * their own rule, or by the saved printer that is the same one (its id or address).
 */
export async function printerFilter(ctx: QueryCtx, orgId: Id<"orgs">, role: Role, me: Id<"users">) {
  if (manages(role)) return () => true;
  const rules = await ctx.db.query("orgdocs").withIndex("by_org_kind", (q) => q.eq("orgId", orgId).eq("kind", DEVICE)).collect();
  const blocked = new Set(rules.filter((d) => !allowed(d, role, me)).map((d) => d.docId));
  const saved = new Set<string>();
  for (const d of await ctx.db.query("orgdocs").withIndex("by_org_kind", (q) => q.eq("orgId", orgId).eq("kind", "printer").eq("deleted", false)).collect()) {
    if (allowed(d, role, me)) continue;
    saved.add(d.docId.toLowerCase());
    const address = /"address"\s*:\s*"([^"]{4,200})"/.exec(d.body ?? "")?.[1];
    if (address) saved.add(address.toLowerCase());
  }
  return (owner: Id<"users">, device: string, p: { id: string }) => {
    if (owner === me) return true;
    // "tcp://192.168.1.5:9100" is the saved printer with address "192.168.1.5".
    const id = p.id.toLowerCase();
    const bare = id.replace(/^[a-z]+:\/\//, "").replace(/(:9100)?([/?].*)?$/, "");
    return !blocked.has(deviceKey(owner, device, p.id)) && !saved.has(id) && !saved.has(bare);
  };
}

/** Devices of everyone working in the organization now, with the printers they offer. */
export async function teamHosts(ctx: QueryCtx, orgId: Id<"orgs">) {
  const out: { host: Doc<"hosts">; user: Doc<"users"> }[] = [];
  for (const m of await members(ctx, orgId)) {
    const user = await ctx.db.get(m.userId);
    if (!user || user.orgId !== orgId || user.disabled) continue;
    for (const host of await ctx.db.query("hosts").withIndex("by_user", (q) => q.eq("userId", user._id)).collect()) {
      if (await ctx.db.get(host.sessionId)) out.push({ host, user });
    }
  }
  return out;
}

/** Every printer the team's devices offer, as an item with an access rule. */
async function offeredPrinters(ctx: QueryCtx, orgId: Id<"orgs">) {
  return (await teamHosts(ctx, orgId)).flatMap(({ host, user }) =>
    host.printers.map((p) => ({ id: deviceKey(user._id, host.device, p.id), name: `${p.name} on ${host.device}`, by: user.email, seen: host.seen })),
  );
}

// ---------------- for owners and admins ----------------

async function manager(ctx: QueryCtx | MutationCtx, token: string) {
  const { user } = await session(ctx, token);
  const { org, role } = await entitledRead(ctx, user);
  if (!org || !manages(role)) throw new ConvexError("role");
  return { user, org, role };
}

/** Everything shared, who may use it, what was deleted lately, and the people to choose from. */
export const items = query({
  args: { token: v.string() },
  handler: async (ctx, { token }) => {
    const { org } = await manager(ctx, token);
    const people = [];
    for (const m of await members(ctx, org._id)) {
      const u = await ctx.db.get(m.userId);
      if (u) people.push({ id: u._id, email: u.email, role: m.role, always: manages(m.role as Role) });
    }
    const kept = (gone: boolean) =>
      Promise.all(SHARED_KINDS.map((kind) => ctx.db.query("orgdocs").withIndex("by_org_kind", (q) => q.eq("orgId", org._id).eq("kind", kind).eq("deleted", gone)).collect())).then((x) => x.flat());
    const row = (d: Doc<"orgdocs">) => ({ kind: kindOf(d), id: d.docId, name: d.name ?? docName(d.body, d.docId), by: d.by ?? "", updated: d.updated, access: d.access ?? null });
    const items = (await kept(false)).map(row);
    const deleted = (await kept(true))
      .filter((d) => d.deletedAt && (d.body || d.storageId))
      .map((d) => ({ ...row(d), deleted: d.deletedAt!, until: d.deletedAt! + TRASH_DAYS * 86_400_000 }));
    for (const p of await offeredPrinters(ctx, org._id)) {
      if (items.some((i) => i.kind === DEVICE && i.id === p.id)) continue;
      const rule = await findDoc(ctx, org._id, DEVICE, p.id);
      items.push({ kind: DEVICE, id: p.id, name: p.name, by: p.by, updated: p.seen, access: rule?.access ?? null });
    }
    items.sort((a, b) => a.name.localeCompare(b.name));
    deleted.sort((a, b) => b.deleted - a.deleted);
    return { items, deleted, people };
  },
});

/** Who may use an item: null = everyone, else these people (owners and admins always). */
export const setAccess = mutation({
  args: { token: v.string(), kind: v.string(), id: v.string(), access: v.union(v.null(), v.array(v.string())) },
  handler: async (ctx, { token, kind, id, access }) => {
    const { org } = await manager(ctx, token);
    const people = new Set((await members(ctx, org._id)).map((m) => m.userId as string));
    const list = access ? [...new Set(access)].filter((x) => people.has(x)) : undefined;
    const old = await findDoc(ctx, org._id, kind, id);
    let name = old?.name ?? id;
    if (kind === DEVICE) {
      const offered = (await offeredPrinters(ctx, org._id)).find((p) => p.id === id);
      if (!old && !offered) throw new ConvexError("not_found");
      name = offered?.name ?? name;
      const rev = await nextRev(ctx, org._id);
      if (old) await ctx.db.patch(old._id, { access: list, name, rev });
      else await ctx.db.insert("orgdocs", { orgId: org._id, docId: id, kind, name, rev, updated: Date.now(), deleted: false, size: 0, access: list });
    } else {
      if (!old || old.deleted || !isShared(kind)) throw new ConvexError("not_found");
      await ctx.db.patch(old._id, { access: list, rev: await nextRev(ctx, org._id) });
      await mirror(ctx, org._id, (await ctx.db.get(old._id))!);
    }
    await recordBy(ctx, token, "doc.access", name, !list ? "everyone" : list.length ? `${list.length} chosen` : "owner and admins");
  },
});

/** Deletes an item for everyone, from the website; it goes to the trash like any other. */
export const remove = mutation({
  args: { token: v.string(), kind: v.string(), id: v.string() },
  handler: async (ctx, { token, kind, id }) => {
    const { user, org, role } = await manager(ctx, token);
    const old = await findDoc(ctx, org._id, kind, id);
    if (!old || old.deleted || !isShared(kind)) throw new ConvexError("not_found");
    const w = { user, org, role, ent: (await entitled(ctx, user)).ent };
    const r = await put(ctx, w, { kind, id, updated: Math.max(Date.now(), old.updated + 1), deleted: true });
    if (r.status !== "ok") throw new ConvexError(r.status === "plan" ? "plan:sharedLibrary" : r.status);
    if (r.changed) await recordDocs(ctx, token, "doc", [r.changed]);
  },
});

/** Brings a deleted item back for everyone who could use it. */
export const restore = mutation({
  args: { token: v.string(), kind: v.string(), id: v.string() },
  handler: async (ctx, { token, kind, id }) => {
    const { org } = await manager(ctx, token);
    const d = await findDoc(ctx, org._id, kind, id);
    if (!d || !d.deleted || !(d.body || d.storageId)) throw new ConvexError("not_found");
    // Newer than the deletion on every device.
    const updated = Math.max(Date.now(), d.updated + 1);
    await ctx.db.patch(d._id, { deleted: false, deletedAt: undefined, keep: undefined, updated, rev: await nextRev(ctx, org._id) });
    await mirror(ctx, org._id, (await ctx.db.get(d._id))!);
    await recordBy(ctx, token, "doc.restore", d.name ?? d.docId, kind);
  },
});

/** Daily: empties the trash of what was deleted over 30 days ago. */
export const purge = internalMutation({
  args: {},
  handler: async (ctx) => {
    const before = Date.now() - TRASH_DAYS * 86_400_000;
    const old = await ctx.db.query("orgdocs").withIndex("by_deleted", (q) => q.eq("deleted", true).gt("deletedAt", 0).lt("deletedAt", before)).take(200);
    for (const d of old) {
      await ctx.db.patch(d._id, { body: undefined, storageId: undefined, size: 0, deletedAt: undefined });
      await dropFile(ctx, d.storageId);
    }
    if (old.length === 200) await ctx.scheduler.runAfter(0, internal.workspace.purge, {});
    return { removed: old.length };
  },
});

// ---------------- names of labels stored as files ----------------

export const fileOf = internalQuery({
  args: { id: v.id("orgdocs") },
  handler: async (ctx, { id }): Promise<Id<"_storage"> | null> => (await ctx.db.get(id))?.storageId ?? null,
});

export const setName = internalMutation({
  args: { id: v.id("orgdocs"), storageId: v.id("_storage"), name: v.string(), fields: v.array(v.string()) },
  handler: async (ctx, { id, storageId, name, fields }) => {
    const d = await ctx.db.get(id);
    if (d && d.storageId === storageId) await ctx.db.patch(id, { name, fields });
  },
});

/** Reads a label's name and its data fields from its file (a mutation cannot read files). */
export const describe = internalAction({
  args: { id: v.id("orgdocs") },
  handler: async (ctx, { id }): Promise<void> => {
    const storageId: Id<"_storage"> | null = await ctx.runQuery(internal.workspace.fileOf, { id });
    const file = storageId && (await ctx.storage.get(storageId));
    if (!storageId || !file) return;
    let label: { name?: unknown; elements?: unknown };
    try {
      label = JSON.parse(await file.text());
    } catch (e) {
      console.warn(`label ${id} is not JSON`, e);
      return;
    }
    const fields = [...new Set([...JSON.stringify(label.elements ?? []).matchAll(/\{\{([^{}]{1,80})\}\}/g)].map((m) => m[1]))].slice(0, 200);
    const name = typeof label.name === "string" && label.name.trim() ? label.name.trim().slice(0, 120) : "Untitled label";
    await ctx.runMutation(internal.workspace.setName, { id, storageId, name, fields });
  },
});
