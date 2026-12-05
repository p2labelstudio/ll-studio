import { ConvexError, v } from "convex/values";
import { mutation, query } from "./_generated/server";
import type { MutationCtx } from "./_generated/server";
import type { Doc } from "./_generated/dataModel";
import { session } from "./lib";
import { recordBy } from "./ext";
import { entitled } from "./orgs";

// Printing through another device on the same account.
//
// A device with printers (the host) checks in with `publish` while LL Studio is open:
// it lists the printers it reaches and receives the jobs waiting for it. Another device
// lists those printers with `printers`, uploads the label (sync:uploadUrl) and calls
// `send`; the host `claim`s the job, prints it with its own printer settings and
// `finish`es it; the sender follows with `job`.

/** A host that has not checked in for this long is shown as offline. */
const ONLINE_MS = 45_000;
/** For this long after someone looks for or uses a remote printer, hosts check in often. */
const ACTIVE_MS = 10 * 60_000;
/** A job nobody picked up is given up after this long. */
const QUEUE_MS = 30 * 60_000;
/** A job being printed that never finished (the host closed) is failed after this long. */
const PRINTING_MS = 15 * 60_000;
const MAX_PRINTERS = 30;
const MAX_QUEUED = 50;

const printer = v.object({ id: v.string(), name: v.string(), kind: v.string(), dpi: v.number() });

async function settle(ctx: MutationCtx, job: Doc<"jobs">, status: string, message: string) {
  if (job.storageId) await ctx.storage.delete(job.storageId);
  await ctx.db.patch(job._id, { status, message, storageId: undefined, updated: Date.now() });
}

/** Host check-in: the printers this device reaches; returns the jobs waiting for it. */
export const publish = mutation({
  args: { token: v.string(), platform: v.string(), printers: v.array(printer) },
  handler: async (ctx, { token, platform, printers }) => {
    const { user, session: me } = await session(ctx, token);
    const now = Date.now();
    const list = printers
      .slice(0, MAX_PRINTERS)
      .map((p) => ({ id: p.id.slice(0, 200), name: p.name.slice(0, 120), kind: p.kind.slice(0, 20), dpi: p.dpi }));
    const host = await ctx.db.query("hosts").withIndex("by_session", (q) => q.eq("sessionId", me._id)).first();
    if (host) {
      await ctx.db.patch(host._id, { printers: list, platform, device: me.device, seen: now });
    } else {
      await ctx.db.insert("hosts", { userId: user._id, sessionId: me._id, device: me.device, platform, printers: list, seen: now });
    }
    const waiting = await ctx.db
      .query("jobs")
      .withIndex("by_host_status", (q) => q.eq("hostSession", me._id).eq("status", "queued"))
      .collect();
    const jobs = [];
    for (const j of waiting) {
      if (now - j.created > QUEUE_MS) {
        await settle(ctx, j, "failed", "It waited too long for this device.");
      } else if (!list.some((p) => p.id === j.printerId)) {
        await settle(ctx, j, "failed", `${j.printerName} is no longer set up on ${me.device}.`);
      } else {
        jobs.push({ id: j._id, printer: j.printerId, name: j.name, from: j.fromDevice, labels: j.labels });
      }
    }
    // Jobs this device started but never finished (it was closed while printing).
    const stuck = await ctx.db
      .query("jobs")
      .withIndex("by_host_status", (q) => q.eq("hostSession", me._id).eq("status", "printing"))
      .collect();
    for (const j of stuck) {
      if (now - j.updated > PRINTING_MS) await settle(ctx, j, "failed", `${me.device} stopped before it finished; check what printed.`);
    }
    return { jobs, busy: now - (user.relayActive ?? 0) < ACTIVE_MS };
  },
});

/** Stops offering this device's printers (it has none left). */
export const withdraw = mutation({
  args: { token: v.string() },
  handler: async (ctx, { token }) => {
    const { session: me } = await session(ctx, token);
    for (const h of await ctx.db.query("hosts").withIndex("by_session", (q) => q.eq("sessionId", me._id)).collect()) {
      await ctx.db.delete(h._id);
    }
  },
});

/** The account's other devices and their printers. */
export const printers = mutation({
  args: { token: v.string() },
  handler: async (ctx, { token }) => {
    const { user, session: me } = await session(ctx, token);
    const now = Date.now();
    // Printing through other devices is a Team feature; older apps just see no devices.
    if (!(await entitled(ctx, user)).ent.features.remotePrinting) return [];
    // Hosts check in often while someone is choosing or using a remote printer.
    await ctx.db.patch(user._id, { relayActive: now });
    const devices = [];
    for (const h of await ctx.db.query("hosts").withIndex("by_user", (q) => q.eq("userId", user._id)).collect()) {
      if (h.sessionId === me._id) continue;
      if (!(await ctx.db.get(h.sessionId))) {
        await ctx.db.delete(h._id);
        continue;
      }
      if (h.printers.length === 0) continue;
      devices.push({ host: h.sessionId, device: h.device, platform: h.platform, online: now - h.seen < ONLINE_MS, seen: h.seen, printers: h.printers });
    }
    devices.sort((a, b) => a.device.localeCompare(b.device));
    return devices;
  },
});

/** Sends a job; the label was uploaded to `storageId` (sync:uploadUrl). */
export const send = mutation({
  args: {
    token: v.string(),
    host: v.string(),
    printer: v.string(),
    storageId: v.id("_storage"),
    name: v.string(),
    labels: v.number(),
    options: v.string(),
  },
  handler: async (ctx, args) => {
    const { user, session: me } = await session(ctx, args.token);
    const now = Date.now();
    if (!(await entitled(ctx, user)).ent.features.remotePrinting) {
      await ctx.storage.delete(args.storageId);
      throw new ConvexError("plan:remotePrinting");
    }
    const hostId = ctx.db.normalizeId("sessions", args.host);
    const host = hostId ? await ctx.db.query("hosts").withIndex("by_session", (q) => q.eq("sessionId", hostId)).first() : null;
    const target = host && host.userId === user._id ? host.printers.find((p) => p.id === args.printer) : undefined;
    if (!host || !target) {
      await ctx.storage.delete(args.storageId);
      throw new ConvexError("That printer is no longer offered by the other device.");
    }
    const queued = await ctx.db
      .query("jobs")
      .withIndex("by_host_status", (q) => q.eq("hostSession", host.sessionId).eq("status", "queued"))
      .collect();
    if (queued.length >= MAX_QUEUED) {
      await ctx.storage.delete(args.storageId);
      throw new ConvexError(`${host.device} already has ${queued.length} prints waiting.`);
    }
    await ctx.db.patch(user._id, { relayActive: now });
    const id = await ctx.db.insert("jobs", {
      userId: user._id,
      hostSession: host.sessionId,
      fromSession: me._id,
      fromDevice: me.device,
      printerId: target.id,
      printerName: target.name,
      name: args.name.slice(0, 120),
      labels: args.labels,
      storageId: args.storageId,
      options: args.options.slice(0, 20_000),
      status: "queued",
      created: now,
      updated: now,
    });
    await recordBy(ctx, args.token, "remote.send", args.name.slice(0, 120), `${args.labels} label(s) to ${target.name} on ${host.device}`);
    return { id, online: now - host.seen < ONLINE_MS, device: host.device };
  },
});

async function mine(ctx: MutationCtx, token: string, id: string, side: "host" | "sender") {
  const { session: me } = await session(ctx, token);
  const jobId = ctx.db.normalizeId("jobs", id);
  const job = jobId ? await ctx.db.get(jobId) : null;
  if (!job || (side === "host" ? job.hostSession : job.fromSession) !== me._id) throw new ConvexError("No such print.");
  return job;
}

/** The host takes a job: where to fetch the label, and the options. */
export const claim = mutation({
  args: { token: v.string(), id: v.string() },
  handler: async (ctx, { token, id }) => {
    const job = await mine(ctx, token, id, "host");
    if (job.status !== "queued" || !job.storageId) return null;
    await ctx.db.patch(job._id, { status: "printing", updated: Date.now() });
    return { url: await ctx.storage.getUrl(job.storageId), options: job.options, printer: job.printerId, name: job.name, from: job.fromDevice };
  },
});

/** The host reports the result. */
export const finish = mutation({
  args: { token: v.string(), id: v.string(), ok: v.boolean(), message: v.string() },
  handler: async (ctx, { token, id, ok, message }) => {
    const job = await mine(ctx, token, id, "host");
    if (job.status === "printing" || job.status === "queued") await settle(ctx, job, ok ? "done" : "failed", message.slice(0, 500));
  },
});

/** The sender takes back a job that has not started printing. */
export const cancel = mutation({
  args: { token: v.string(), id: v.string() },
  handler: async (ctx, { token, id }) => {
    const job = await mine(ctx, token, id, "sender");
    if (job.status === "queued") await settle(ctx, job, "cancelled", "Cancelled");
  },
});

/** The sender follows its job. */
export const job = query({
  args: { token: v.string(), id: v.string() },
  handler: async (ctx, { token, id }) => {
    const { session: me } = await session(ctx, token);
    const jobId = ctx.db.normalizeId("jobs", id);
    const job = jobId ? await ctx.db.get(jobId) : null;
    if (!job || job.fromSession !== me._id) return null;
    const host = await ctx.db.query("hosts").withIndex("by_session", (q) => q.eq("sessionId", job.hostSession)).first();
    return { status: job.status, message: job.message ?? null, online: !!host && Date.now() - host.seen < ONLINE_MS };
  },
});
