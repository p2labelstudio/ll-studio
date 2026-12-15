import { ConvexError, v } from "convex/values";
import { mutation, query } from "./_generated/server";
import { account } from "./lib";
import { docName, recordDocs } from "./ext";
import { entitled, entitledRead } from "./orgs";
import { CAN } from "./plans";
import { KINDS } from "./schema";
import { allowed, dropFile, isShared, passOn } from "./workspace";

/** Labels an account may keep in the cloud on a plan without a limit (a safety cap). */
const MAX_TEMPLATES = 5000;
const MAX_BODY = 800_000;
const MAX_FILE = 30 * 1024 * 1024;
/** Print-history entries kept per account; older ones are dropped. */
const MAX_HISTORY = 2000;

/** Changes after `cursor`, oldest first. Ask again from the returned cursor while `more`. */
export const pull = query({
  // `own`: only what stays with the person (the rest syncs through workspace.ts).
  args: { token: v.string(), cursor: v.number(), limit: v.optional(v.number()), own: v.optional(v.boolean()) },
  handler: async (ctx, { token, cursor, limit, own }) => {
    const user = await account(ctx, token);
    const n = Math.min(Math.max(limit ?? 50, 1), 100);
    const rows = await ctx.db
      .query("docs")
      .withIndex("by_user_rev", (q) => q.eq("userId", user._id).gt("rev", cursor))
      .take(n + 1);
    const page = rows.slice(0, n);
    const docs = await Promise.all(
      page.filter((d) => !own || !isShared(d.kind)).map(async (d) => ({
        kind: d.kind,
        id: d.docId,
        rev: d.rev,
        updated: d.updated,
        deleted: d.deleted,
        keep: d.keep ?? false,
        body: d.body ?? null,
        url: d.storageId ? await ctx.storage.getUrl(d.storageId) : null,
        size: d.size,
      })),
    );
    return { docs, cursor: page.length ? page[page.length - 1].rev : cursor, more: rows.length > n };
  },
});

/** Where to upload a large document; pass the returned storage id to `push`. */
export const uploadUrl = mutation({
  args: { token: v.string() },
  handler: async (ctx, { token }) => {
    await account(ctx, token);
    return await ctx.storage.generateUploadUrl();
  },
});

const change = v.object({
  kind: v.string(),
  id: v.string(),
  updated: v.number(),
  deleted: v.boolean(),
  /** With `deleted`: taken out of the cloud only; other devices keep their copy. */
  keep: v.optional(v.boolean()),
  body: v.optional(v.string()),
  storageId: v.optional(v.id("_storage")),
  /**
   * The revision of this document the device last saw. When the cloud has a newer one
   * (changed on another device meanwhile) the change is answered `conflict` and nothing is
   * overwritten: the app keeps its version as a copy. Without it the newest change wins.
   */
  base: v.optional(v.number()),
});

/**
 * Stores changes made on a device. The newest change to a document wins; an older one
 * is answered with `stale`, and the device picks up the newer copy on its next pull.
 * On a plan without cloud sync every change is answered `plan` (the cloud copy stays
 * readable); a print-only member's labels are answered `role`.
 */
export const push = mutation({
  args: { token: v.string(), docs: v.array(change) },
  handler: async (ctx, { token, docs }) => {
    const user = await account(ctx, token);
    if (docs.length > 50) throw new ConvexError("too_many");
    const { org, role, ent } = await entitled(ctx, user);
    const accepted: typeof docs = [];
    const maxTemplates = ent.limits.templates ?? MAX_TEMPLATES;
    let rev = user.rev;
    const results: { kind: string; id: string; status: string; rev: number }[] = [];
    const changed: { kind: string; name: string; deleted: boolean }[] = [];
    for (const c of docs) {
      const answer = (status: string, r = 0) => results.push({ kind: c.kind, id: c.id, status, rev: r });
      const drop = () => dropFile(ctx, c.storageId);
      if (!(KINDS as readonly string[]).includes(c.kind) || !c.id || c.id.length > 120) {
        await drop();
        answer("invalid");
        continue;
      }
      if (!ent.features.sync) {
        await drop();
        answer("plan");
        continue;
      }
      if (c.kind === "template" && !CAN.design(role)) {
        await drop();
        answer("role");
        continue;
      }
      let size = c.body?.length ?? 0;
      if (c.storageId) size = (await ctx.db.system.get(c.storageId))?.size ?? 0;
      if ((c.body?.length ?? 0) > MAX_BODY || size > MAX_FILE) {
        await drop();
        answer("too_large");
        continue;
      }
      const existing = await ctx.db
        .query("docs")
        .withIndex("by_user_doc", (q) => q.eq("userId", user._id).eq("kind", c.kind).eq("docId", c.id))
        .first();
      if (existing && c.base !== undefined && existing.rev > c.base && existing.updated !== c.updated) {
        await drop();
        answer("conflict", existing.rev);
        continue;
      }
      if (existing && existing.updated > c.updated) {
        await drop();
        answer("stale", existing.rev);
        continue;
      }
      if (c.kind === "template" && !c.deleted && (!existing || existing.deleted)) {
        const kept = await ctx.db
          .query("docs")
          .withIndex("by_user_doc", (q) => q.eq("userId", user._id).eq("kind", "template"))
          .collect();
        if (kept.filter((d) => !d.deleted).length >= maxTemplates) {
          await drop();
          answer("limit");
          continue;
        }
      }
      rev += 1;
      const fields = {
        rev,
        updated: c.updated,
        deleted: c.deleted,
        keep: c.deleted && c.keep ? true : undefined,
        body: c.deleted ? undefined : c.body,
        storageId: c.deleted ? undefined : c.storageId,
        size: c.deleted ? 0 : size,
      };
      if (c.deleted) await drop();
      if (existing) {
        await ctx.db.patch(existing._id, fields);
        if (existing.storageId !== fields.storageId) await dropFile(ctx, existing.storageId);
      } else {
        await ctx.db.insert("docs", { userId: user._id, kind: c.kind, docId: c.id, ...fields });
      }
      answer("ok", rev);
      accepted.push(c);
      // Print history entries are prints (logged as such); the rest is logged by name.
      if (c.kind !== "history") changed.push({ kind: c.kind, name: docName(c.body ?? existing?.body, c.id), deleted: c.deleted });
    }
    if (rev !== user.rev) await ctx.db.patch(user._id, { rev });
    // Labels, printers and data files come this way only from apps older than the workspace.
    await passOn(ctx, { org, role, ent, user }, accepted);
    await recordDocs(ctx, token, "doc", changed);
    if (docs.some((c) => c.kind === "history")) {
      const history = await ctx.db
        .query("docs")
        .withIndex("by_user_doc", (q) => q.eq("userId", user._id).eq("kind", "history"))
        .collect();
      const extra = history.length - MAX_HISTORY;
      if (extra > 0) {
        for (const old of history.sort((a, b) => a.updated - b.updated).slice(0, extra)) await ctx.db.delete(old._id);
      }
    }
    return { results, rev };
  },
});

/** What the account holds, for the account screen. */
export const summary = query({
  args: { token: v.string() },
  handler: async (ctx, { token }) => {
    const user = await account(ctx, token);
    const counts: Record<string, number> = {};
    let bytes = 0;
    for await (const d of ctx.db.query("docs").withIndex("by_user_rev", (q) => q.eq("userId", user._id))) {
      if (d.deleted || (user.pooled && isShared(d.kind))) continue;
      counts[d.kind] = (counts[d.kind] ?? 0) + 1;
      bytes += d.size;
    }
    const { org, role, ent } = await entitledRead(ctx, user);
    if (org && user.pooled) {
      for await (const d of ctx.db.query("orgdocs").withIndex("by_org_rev", (q) => q.eq("orgId", org._id))) {
        const kind = d.kind ?? "template";
        if (d.deleted || !isShared(kind) || !allowed(d, role, user._id)) continue;
        counts[kind] = (counts[kind] ?? 0) + 1;
        bytes += d.size;
      }
    }
    return {
      email: user.email,
      counts,
      bytes,
      maxTemplates: ent?.limits.templates ?? MAX_TEMPLATES,
      plan: ent?.plan.id ?? "business",
      sync: ent?.features.sync ?? true,
    };
  },
});
