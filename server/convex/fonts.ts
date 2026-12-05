import { v } from "convex/values";
import { internalMutation, query } from "./_generated/server";

// The font library: open-licence fonts the apps download when the user adds them.
// Files are put here with tools/upload-fonts.mjs, which calls the internal functions
// below through `npx convex run` (only someone with access to the deployment can).

/** Every font file in the library, by family. Anyone may read it; no account needed. */
export const list = query({
  args: {},
  handler: async (ctx) => {
    const rows = await ctx.db.query("fonts").collect();
    const files = await Promise.all(
      rows.map(async (f) => ({
        family: f.family,
        group: f.group,
        file: f.file,
        size: f.size,
        url: await ctx.storage.getUrl(f.storageId),
      })),
    );
    return files.sort((a, b) => a.family.localeCompare(b.family) || a.file.localeCompare(b.file));
  },
});

export const uploadUrl = internalMutation({
  args: {},
  handler: async (ctx) => await ctx.storage.generateUploadUrl(),
});

/** Adds a file to the library, replacing a file of the same name. */
export const put = internalMutation({
  args: { family: v.string(), group: v.string(), file: v.string(), storageId: v.id("_storage"), size: v.number() },
  handler: async (ctx, f) => {
    const old = await ctx.db
      .query("fonts")
      .withIndex("by_file", (q) => q.eq("file", f.file))
      .unique();
    if (old) {
      await ctx.storage.delete(old.storageId);
      await ctx.db.delete(old._id);
    }
    await ctx.db.insert("fonts", f);
  },
});

/** Files already in the library, so the upload tool skips them. */
export const files = internalMutation({
  args: {},
  handler: async (ctx) => (await ctx.db.query("fonts").collect()).map((f) => ({ file: f.file, size: f.size })),
});
