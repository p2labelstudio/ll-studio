// The organization's shared label library (Team and up). It syncs like an account's own
// labels (sync.ts), but every member sees it and editors change it; print-only members
// only read it.
import { ConvexError, v } from "convex/values";
import { mutation, query } from "./_generated/server";
import { session } from "./lib";
import { docName, recordDocs } from "./ext";
import { entitled, entitledRead, need } from "./orgs";
import { CAN } from "./plans";

const MAX_BODY = 800_000;
const MAX_FILE = 30 * 1024 * 1024;
const MAX_SHARED = 5000;

/** Shared labels changed after `cursor`, oldest first; `locked` when the plan has no library. */
export const pull = query({
  args: { token: v.string(), cursor: v.number(), limit: v.optional(v.number()) },
  handler: async (ctx, { token, cursor, limit }) => {
    const { user } = await session(ctx, token);
    const { org, ent } = await entitledRead(ctx, user);
    if (!org || !ent) return { docs: [], cursor, more: false, locked: false, org: null };
    const n = Math.min(Math.max(limit ?? 50, 1), 100);
    // Without the feature (a downgrade) the library stays readable but cannot change.
    const rows = await ctx.db
      .query("orgdocs")
      .withIndex("by_org_rev", (q) => q.eq("orgId", org._id).gt("rev", cursor))
      .take(n + 1);
    const page = rows.slice(0, n);
    const docs = await Promise.all(
      page.map(async (d) => ({
        kind: "template",
        id: d.docId,
        rev: d.rev,
        updated: d.updated,
        deleted: d.deleted,
        keep: false,
        body: d.body ?? null,
        url: d.storageId ? await ctx.storage.getUrl(d.storageId) : null,
        size: d.size,
        by: d.by ?? null,
      })),
    );
    return { docs, cursor: page.length ? page[page.length - 1].rev : cursor, more: rows.length > n, locked: !ent.features.sharedLibrary, org: org._id };
  },
});

const change = v.object({
  id: v.string(),
  updated: v.number(),
  deleted: v.boolean(),
  body: v.optional(v.string()),
  storageId: v.optional(v.id("_storage")),
  /** The revision the device last saw; a newer one on the server is a conflict. */
  base: v.optional(v.number()),
});

/**
 * Saves shared labels (editors and up). A change made without seeing a newer save by
 * someone else is answered `conflict` with nothing overwritten: the app keeps its version
 * as a copy.
 */
export const push = mutation({
  args: { token: v.string(), docs: v.array(change) },
  handler: async (ctx, { token, docs }) => {
    const { user } = await session(ctx, token);
    const { org, role, ent } = await entitled(ctx, user);
    need(ent, "sharedLibrary");
    if (!CAN.sharedLibraryWrite(role)) throw new ConvexError("role");
    if (docs.length > 50) throw new ConvexError("too_many");
    let rev = org.rev;
    const results: { id: string; status: string; rev: number }[] = [];
    const changed: { kind: string; name: string; deleted: boolean }[] = [];
    for (const c of docs) {
      const drop = async () => {
        if (c.storageId) await ctx.storage.delete(c.storageId);
      };
      if (!c.id || c.id.length > 120) {
        await drop();
        results.push({ id: c.id, status: "invalid", rev: 0 });
        continue;
      }
      let size = c.body?.length ?? 0;
      if (c.storageId) size = (await ctx.db.system.get(c.storageId))?.size ?? 0;
      if ((c.body?.length ?? 0) > MAX_BODY || size > MAX_FILE) {
        await drop();
        results.push({ id: c.id, status: "too_large", rev: 0 });
        continue;
      }
      const existing = await ctx.db.query("orgdocs").withIndex("by_org_doc", (q) => q.eq("orgId", org._id).eq("docId", c.id)).first();
      if (existing && c.base !== undefined && existing.rev > c.base && !existing.deleted) {
        await drop();
        results.push({ id: c.id, status: "conflict", rev: existing.rev });
        continue;
      }
      if (existing && c.base === undefined && existing.updated > c.updated) {
        await drop();
        results.push({ id: c.id, status: "stale", rev: existing.rev });
        continue;
      }
      if (!existing && !c.deleted) {
        const count = (await ctx.db.query("orgdocs").withIndex("by_org_rev", (q) => q.eq("orgId", org._id)).collect()).filter((d) => !d.deleted).length;
        if (count >= MAX_SHARED) {
          await drop();
          results.push({ id: c.id, status: "limit", rev: 0 });
          continue;
        }
      }
      rev += 1;
      const fields = {
        rev,
        updated: c.updated,
        deleted: c.deleted,
        body: c.deleted ? undefined : c.body,
        storageId: c.deleted ? undefined : c.storageId,
        size: c.deleted ? 0 : size,
        by: user.email,
      };
      if (c.deleted) await drop();
      if (existing) {
        if (existing.storageId && existing.storageId !== fields.storageId) await ctx.storage.delete(existing.storageId);
        await ctx.db.patch(existing._id, fields);
      } else {
        await ctx.db.insert("orgdocs", { orgId: org._id, docId: c.id, ...fields });
      }
      results.push({ id: c.id, status: "ok", rev });
      changed.push({ kind: "template", name: docName(c.body ?? existing?.body, c.id), deleted: c.deleted });
    }
    if (rev !== org.rev) await ctx.db.patch(org._id, { rev });
    await recordDocs(ctx, token, "library", changed);
    return { results, rev };
  },
});
