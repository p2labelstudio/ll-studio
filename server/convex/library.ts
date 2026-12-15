// The team's shared labels, for programs: the same labels everyone's apps have
// (workspace.ts), by themselves. Editors change them; print-only members only read them.
import { ConvexError, v } from "convex/values";
import { mutation, query } from "./_generated/server";
import { session } from "./lib";
import { recordDocs } from "./ext";
import { entitled, entitledRead, need } from "./orgs";
import { CAN } from "./plans";
import { allowed, kindOf, put } from "./workspace";

/** Shared labels changed after `cursor`, oldest first; `locked` when the plan has no library. */
export const pull = query({
  args: { token: v.string(), cursor: v.number(), limit: v.optional(v.number()) },
  handler: async (ctx, { token, cursor, limit }) => {
    const { user } = await session(ctx, token);
    const { org, role, ent } = await entitledRead(ctx, user);
    if (!org || !ent) return { docs: [], cursor, more: false, locked: false, org: null };
    const n = Math.min(Math.max(limit ?? 50, 1), 100);
    // Without the feature (a downgrade) the library stays readable but cannot change.
    const rows = await ctx.db
      .query("orgdocs")
      .withIndex("by_org_rev", (q) => q.eq("orgId", org._id).gt("rev", cursor))
      .take(n + 1);
    const page = rows.slice(0, n);
    const docs = await Promise.all(
      page
        .filter((d) => kindOf(d) === "template" && allowed(d, role, user._id))
        .map(async (d) => ({
          kind: "template",
          id: d.docId,
          rev: d.rev,
          updated: d.updated,
          deleted: d.deleted,
          keep: false,
          body: d.deleted ? null : (d.body ?? null),
          url: !d.deleted && d.storageId ? await ctx.storage.getUrl(d.storageId) : null,
          size: d.deleted ? 0 : d.size,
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
  /** The revision last seen; a newer one on the server is a conflict. */
  base: v.optional(v.number()),
});

/** Saves shared labels (editors and up). On a `conflict` nothing is overwritten. */
export const push = mutation({
  args: { token: v.string(), docs: v.array(change) },
  handler: async (ctx, { token, docs }) => {
    const { user } = await session(ctx, token);
    const who = { user, ...(await entitled(ctx, user)) };
    need(who.ent, "sharedLibrary");
    if (!CAN.sharedLibraryWrite(who.role)) throw new ConvexError("role");
    if (docs.length > 50) throw new ConvexError("too_many");
    const results: { id: string; status: string; rev: number }[] = [];
    const changed: { kind: string; name: string; deleted: boolean }[] = [];
    for (const c of docs) {
      const r = await put(ctx, who, { kind: "template", ...c });
      results.push({ id: c.id, status: r.status, rev: r.rev });
      if (r.changed) changed.push(r.changed);
    }
    await recordDocs(ctx, token, "library", changed);
    return { results, rev: (await ctx.db.get(who.org._id))?.rev ?? 0 };
  },
});
