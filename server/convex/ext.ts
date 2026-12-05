// Extension points of the community server. Each function here is a no-op on a community
// server; editions built on top of it may replace this file to add behaviour (for example
// recording what people do). Keep the signatures stable.
import type { Doc, Id } from "./_generated/dataModel";
import type { MutationCtx } from "./_generated/server";

export interface Entry {
  orgId?: Id<"orgs">;
  userId?: Id<"users">;
  email?: string;
  device?: string;
  action: string;
  target?: string;
  detail?: string;
}

/** Something happened (sign-in, a print, a team change). */
export async function record(_ctx: MutationCtx, _e: Entry): Promise<void> {}

/** The same, for the account and device behind a session token. */
export async function recordBy(_ctx: MutationCtx, _token: string, _action: string, _target = "", _detail = ""): Promise<void> {}

/** The same, for a known account. */
export async function recordUser(_ctx: MutationCtx, _user: Doc<"users">, _device: string, _action: string, _target = "", _detail = ""): Promise<void> {}

/** Documents saved or deleted in one sync. */
export async function recordDocs(_ctx: MutationCtx, _token: string, _prefix: "doc" | "library", _changed: { kind: string; name: string; deleted: boolean }[]): Promise<void> {}

/** A synced document's name, from the start of its body (labels, printers and data files carry one). */
export function docName(body: string | undefined, fallback: string): string {
  const m = body ? /"name"\s*:\s*"((?:[^"\\]|\\.){0,120})"/.exec(body.slice(0, 20_000)) : null;
  return m ? m[1].replace(/\\(.)/g, "$1") : fallback;
}
