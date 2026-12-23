export const when = (ms?: number | null) => (ms ? new Date(ms).toISOString().slice(0, 16).replace("T", " ") + " UTC" : "–");
export const day = (ms?: number | null) => (ms ? new Date(ms).toISOString().slice(0, 10) : "–");
export const lim = (n: number | null | undefined) => (n === null || n === undefined ? "Unlimited" : String(n));

const names: Record<string, string> = {
  "account.signup": "Created the account",
  "account.signin": "Signed in",
  "account.signin_failed": "Wrong password",
  "account.signout": "Signed out",
  "account.signout_device": "Signed out a device",
  "account.delete": "Deleted the account",
  "station.release": "Removed {target} from the plan's print stations",
  "printer.release": "Removed printer {target} from the plan",
  "team.invite": "Invited {target} as {detail}",
  "team.revoke": "Cancelled the invite to {target}",
  "team.join": "Joined {target}",
  "team.role": "Changed {target}'s role ({detail})",
  "team.remove": "Removed {target}",
  "team.leave": "Left {target}",
  "team.transfer": "Made {target} the owner",
  "team.switch": "Switched to {target}",
  "team.rename": "Renamed the team to {target}",
  "billing.open": "Opened billing ({target})",
  "billing.change": "Plan changed: {target}, {detail}",
  "billing.seats": "Seats: {target}",
  "library.save": 'Shared library: saved "{target}"',
  "library.delete": 'Shared library: deleted "{target}"',
  print: 'Printed "{target}" ({detail})',
  "remote.send": 'Sent "{target}" to another device ({detail})',
  "doc.save": 'Saved {detail} "{target}"',
  "doc.access": 'Changed who can use "{target}" ({detail})',
  "doc.restore": 'Restored {detail} "{target}"',
  "doc.delete": 'Deleted {detail} "{target}"',
};

export type Row = { id?: string; at: number; email?: string; role?: string; device?: string; action: string; target?: string; detail?: string; actor?: string; orgId?: string };

/** The sentence for an activity row. */
export function wording(r: Row): string {
  const t = names[r.action];
  if (!t) return r.action.startsWith("admin.") ? `${r.actor ?? "Staff"} (LL Studio staff): ${r.action.slice(6)} ${r.target ?? ""} ${r.detail ?? ""}`.trim() : r.action;
  return t.replace("{target}", r.target ?? "").replace("{detail}", r.detail ?? "").replace(" ()", "");
}
