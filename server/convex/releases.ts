import { query } from "./_generated/server";

/** The newest app release (also GET /release); published with admin:publishRelease. */
export const latest = query({
  args: {},
  handler: async (ctx) => {
    const r = await ctx.db.query("releases").withIndex("by_published").order("desc").first();
    return r ? { version: r.version, published: r.published, windowsUrl: r.windowsUrl, androidUrl: r.androidUrl, notes: r.notes } : null;
  },
});
