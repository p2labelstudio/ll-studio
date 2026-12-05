import { ConvexError } from "convex/values";
import type { Doc } from "./_generated/dataModel";
import type { MutationCtx, QueryCtx } from "./_generated/server";

export async function sha256(text: string): Promise<string> {
  const bytes = await crypto.subtle.digest("SHA-256", new TextEncoder().encode(text));
  return [...new Uint8Array(bytes)].map((b) => b.toString(16).padStart(2, "0")).join("");
}

/** The signed-in account for a session token; throws "signed_out" otherwise. */
export async function account(ctx: QueryCtx | MutationCtx, token: string): Promise<Doc<"users">> {
  const tokenHash = await sha256(token);
  const session = await ctx.db
    .query("sessions")
    .withIndex("by_token", (q) => q.eq("tokenHash", tokenHash))
    .first();
  const user = session && (await ctx.db.get(session.userId));
  if (!user) throw new ConvexError("signed_out");
  return user;
}

/** The account and the session (device) behind a token; throws "signed_out" otherwise. */
export async function session(ctx: QueryCtx | MutationCtx, token: string): Promise<{ user: Doc<"users">; session: Doc<"sessions"> }> {
  const tokenHash = await sha256(token);
  const found = await ctx.db
    .query("sessions")
    .withIndex("by_token", (q) => q.eq("tokenHash", tokenHash))
    .first();
  const user = found && (await ctx.db.get(found.userId));
  if (!user || !found) throw new ConvexError("signed_out");
  if (user.disabled) throw new ConvexError("account_disabled");
  return { user, session: found };
}
