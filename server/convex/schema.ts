import { defineSchema, defineTable } from "convex/server";
import { v } from "convex/values";

// One table of synced documents serves every kind of data the apps share. Each change
// gets the account's next revision number, so a device asks only for "everything after
// revision N".
export const KINDS = ["template", "printer", "settings", "data", "history"] as const;

export default defineSchema({
  users: defineTable({
    email: v.string(),
    salt: v.string(),
    hash: v.string(),
    created: v.number(),
    /** Revision of the newest synced document. */
    rev: v.number(),
    failures: v.number(),
    lockedUntil: v.number(),
    /** Last time a device looked for, or sent to, another device's printer (ms): hosts
     *  check in often for a while after that, and rarely otherwise. */
    relayActive: v.optional(v.number()),
    /** The organization the account works in now (its personal one unless it joined a team). */
    orgId: v.optional(v.id("orgs")),
    /** Its labels, printers and data files are in the organization's workspace (workspace.ts). */
    pooled: v.optional(v.boolean()),
    /** While they are being moved there: up to this revision so far. */
    poolRev: v.optional(v.number()),
    /**
     * Secret shared by the account's signed-in devices, sealing jobs sent directly over the
     * local network (only a device of this account can open or send them).
     */
    lanKey: v.optional(v.string()),
    /** Suspended by the server's owner (admin:setDisabled): cannot sign in. */
    disabled: v.optional(v.boolean()),
  }).index("by_email", ["email"]),
  /** A team: every account has a personal one; a team has more members and a shared library. */
  orgs: defineTable({
    name: v.string(),
    ownerId: v.id("users"),
    /** Set by a committed owner-deletion batch. No new members until removal completes. */
    deleting: v.optional(v.boolean()),
    created: v.number(),
    /** Revision of the newest shared-library document. */
    rev: v.number(),
  }),
  members: defineTable({
    orgId: v.id("orgs"),
    userId: v.id("users"),
    /** owner, admin, editor or print (print-only). */
    role: v.string(),
    joined: v.number(),
    /** Items still to copy from the organization the person came from (workspace.ts). */
    bring: v.optional(v.object({ from: v.id("orgs"), rev: v.number() })),
  })
    .index("by_org", ["orgId"])
    .index("by_user", ["userId"])
    .index("by_org_user", ["orgId", "userId"]),
  /** An invitation to join an organization, accepted with its code. */
  invites: defineTable({
    orgId: v.id("orgs"),
    email: v.string(),
    role: v.string(),
    codeHash: v.string(),
    by: v.id("users"),
    created: v.number(),
    expires: v.number(),
  })
    .index("by_org", ["orgId"])
    .index("by_code", ["codeHash"])
    .index("by_email", ["email"]),
  /**
   * The organization's workspace: labels, saved printers and data files everyone in it shares
   * (workspace.ts). Kind "device" rows only say who may use a printer another device offers.
   */
  orgdocs: defineTable({
    orgId: v.id("orgs"),
    /** template, printer, data or device; missing on labels from before the workspace. */
    kind: v.optional(v.string()),
    docId: v.string(),
    name: v.optional(v.string()),
    /** A label's data fields ({{…}}), for labels stored as files. */
    fields: v.optional(v.array(v.string())),
    rev: v.number(),
    updated: v.number(),
    deleted: v.boolean(),
    /** In the trash since (ms): body and file stay for 30 days. */
    deletedAt: v.optional(v.number()),
    /** Deleted by taking it out of the cloud: whoever did keeps it on their devices. */
    keep: v.optional(v.boolean()),
    /** Restricted to these people, besides owners and admins; missing = everyone. */
    access: v.optional(v.array(v.string())),
    body: v.optional(v.string()),
    storageId: v.optional(v.id("_storage")),
    size: v.number(),
    /** Who saved it last. */
    by: v.optional(v.string()),
  })
    .index("by_org_rev", ["orgId", "rev"])
    .index("by_org_doc", ["orgId", "docId"])
    .index("by_org_kind", ["orgId", "kind", "deleted"])
    .index("by_deleted", ["deleted", "deletedAt"])
    .index("by_storage", ["storageId"]),
  /**
   * Printers that printed for an organization, one per physical printer (`key` is its
   * identity: Bluetooth address, network address, USB id or Windows printer name).
   * Printers idle for 30 days stop counting toward the plan's limit.
   */
  printers: defineTable({
    orgId: v.id("orgs"),
    key: v.string(),
    name: v.string(),
    kind: v.string(),
    first: v.number(),
    last: v.number(),
    /** Taken off the plan by an admin; it cannot print on this plan for 30 days after. */
    released: v.optional(v.boolean()),
    releasedAt: v.optional(v.number()),
  })
    .index("by_org", ["orgId"])
    .index("by_org_key", ["orgId", "key"]),
  /** App releases for the website's download buttons. */
  releases: defineTable({
    version: v.string(),
    published: v.number(),
    windowsUrl: v.string(),
    androidUrl: v.string(),
    notes: v.string(),
  }).index("by_published", ["published"]),
  /** Password reset codes (sent by email when the server has email set up). */
  resets: defineTable({
    userId: v.id("users"),
    codeHash: v.string(),
    expires: v.number(),
  }).index("by_code", ["codeHash"]).index("by_user", ["userId"]),

  sessions: defineTable({
    userId: v.id("users"),
    tokenHash: v.string(),
    device: v.string(),
    created: v.number(),
    /** Last time the device asked for its plan (ms). */
    seen: v.optional(v.number()),
  })
    .index("by_token", ["tokenHash"])
    .index("by_user", ["userId"]),

  docs: defineTable({
    userId: v.id("users"),
    kind: v.string(),
    /** The id the apps use (template id, printer id, …). */
    docId: v.string(),
    rev: v.number(),
    /** When the device made the change (ms); the newest change wins. */
    updated: v.number(),
    deleted: v.boolean(),
    keep: v.optional(v.boolean()),
    /** Small documents: JSON text. */
    body: v.optional(v.string()),
    /** Large documents (labels with pictures): a stored file. */
    storageId: v.optional(v.id("_storage")),
    size: v.number(),
  })
    .index("by_user_rev", ["userId", "rev"])
    .index("by_user_doc", ["userId", "kind", "docId"])
    .index("by_kind_doc", ["kind", "docId"])
    .index("by_storage", ["storageId"]),

  /**
   * Printing through another device (see relay.ts): each signed-in device lists the
   * printers it reaches itself and checks in while LL Studio is open.
   */
  hosts: defineTable({
    userId: v.id("users"),
    sessionId: v.id("sessions"),
    device: v.string(),
    /** "windows" or "android". */
    platform: v.string(),
    printers: v.array(
      v.object({
        id: v.string(),
        name: v.string(),
        /** How the host reaches it: usb, bluetooth, network, windows, … */
        kind: v.string(),
        dpi: v.number(),
      }),
    ),
    /** Last check-in (ms). */
    seen: v.number(),
  })
    .index("by_user", ["userId"])
    .index("by_session", ["sessionId"]),

  /** A print sent to another device's printer; the label travels as a stored file. */
  jobs: defineTable({
    userId: v.id("users"),
    hostSession: v.id("sessions"),
    fromSession: v.id("sessions"),
    fromDevice: v.string(),
    printerId: v.string(),
    printerName: v.string(),
    /** Label name and how many labels, for the people at both ends. */
    name: v.string(),
    labels: v.number(),
    storageId: v.optional(v.id("_storage")),
    /** Pages, copies, darkness, … as JSON text. */
    options: v.string(),
    /** queued → printing → done | failed | cancelled */
    status: v.string(),
    message: v.optional(v.string()),
    created: v.number(),
    updated: v.number(),
  })
    .index("by_host_status", ["hostSession", "status"])
    .index("by_user", ["userId"]),

  /** The font library (see fonts.ts). */
  fonts: defineTable({
    family: v.string(),
    /** Sans, Serif, Script, … for the library's filter. */
    group: v.string(),
    file: v.string(),
    storageId: v.id("_storage"),
    size: v.number(),
  }).index("by_file", ["file"]),
});
