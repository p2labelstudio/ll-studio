// What makes a community server different: who may sign up, the team with owners and
// editors, no limits and nothing to buy, password changes and the owner's tools.
// Usage: node test/community.mjs   (a disposable server: it changes SIGNUPS and makes accounts)
import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import assert from "node:assert/strict";

const here = new URL("..", import.meta.url);
const url = process.env.CONVEX_URL ?? /CONVEX(?:_SELF_HOSTED)?_URL=(\S+)/.exec(readFileSync(new URL(".env.local", here), "utf8"))[1];

async function call(type, path, args) {
  const r = await fetch(`${url}/api/${type}`, {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ path, args, format: "json" }),
  });
  const j = await r.json();
  if (j.status !== "success") throw new Error(typeof j.errorData === "string" ? j.errorData : j.errorMessage);
  return j.value;
}
const fails = async (p, code) => assert.equal(await p.then(() => "ok", (e) => e.message), code);

function convex(...args) {
  const cli = new URL("node_modules/convex/bin/main.js", here).pathname.replace(/^\/([A-Za-z]:)/, "$1");
  return execFileSync(process.execPath, [cli, ...args], {
    cwd: here,
    encoding: "utf8",
    env: { ...process.env, CONVEX_TMPDIR: new URL(".tmp", here).pathname.replace(/^\/([A-Za-z]:)/, "$1") },
  });
}
const setEnv = (name, value) => convex("env", "set", name, value);

const stamp = Date.now();
const owner = `owner-${stamp}@example.com`;
const editor = `editor-${stamp}@example.com`;
const stranger = `stranger-${stamp}@example.com`;
const password = "correct horse battery";

// Open sign-ups for the owner (the server may already have accounts from other tests).
setEnv("SIGNUPS", "open");
const a = await call("action", "auth:signUp", { email: owner, password, device: "Owner PC" });

// The default: only invited addresses may sign up once the server has accounts.
setEnv("SIGNUPS", "invite");
await fails(call("action", "auth:signUp", { email: stranger, password, device: "x" }), "signups_closed");

// The plan the apps see: the community edition, no limits, nothing to buy.
const status = await call("mutation", "plan:status", { token: a.token });
assert.equal(status.edition, "community");
assert.equal(status.plan.id, "community");
assert.equal(status.can.billing, false);
assert.equal(status.limits.printers, null);
assert.equal(status.limits.devices, null);
assert.equal(status.features.sync, true);
assert.equal(status.features.remotePrinting, true);
assert.equal(status.features.sharedLibrary, true);
assert.equal(status.features.audit, false);
assert.equal(status.server.email, false);
assert.ok(status.lanKey.length === 64);

// Printing is never refused, on any number of printers.
for (let i = 0; i < 12; i++) {
  const r = await call("mutation", "plan:print", { token: a.token, printer: { key: `printer-${i}`, name: `P${i}`, kind: "network" }, label: "Shelf", labels: 1, copies: 1 });
  assert.equal(r.ok, true);
}

// The team: owners and editors only (roles are a paid feature).
await fails(call("mutation", "team:invite", { token: a.token, email: editor, role: "print" }), "bad_role");
await fails(call("mutation", "team:invite", { token: a.token, email: editor, role: "admin" }), "bad_role");
const inv = await call("mutation", "team:invite", { token: a.token, email: editor, role: "editor" });
assert.equal(inv.link, "");
assert.equal(inv.code.length, 10);
// Invited, so this address may sign up, and it joins the team straight away.
const b = await call("action", "auth:signUp", { email: editor, password, device: "Editor phone" });
const team = await call("query", "team:get", { token: a.token });
assert.deepEqual(team.members.map((m) => m.role).sort(), ["editor", "owner"]);
assert.deepEqual(team.roles, ["owner", "editor"]);

// The shared library works for every member.
const pushed = await call("mutation", "library:push", { token: b.token, docs: [{ id: "shared-1", updated: 1, deleted: false, body: '{"name":"Shared shelf"}' }] });
assert.equal(pushed.results[0].status, "ok");
const lib = await call("query", "library:pull", { token: a.token, cursor: 0 });
assert.equal(lib.locked, false);
assert.equal(lib.docs[0].by, editor);

// Printing through another device is on.
await call("mutation", "relay:publish", { token: b.token, platform: "android", printers: [{ id: "bt1", name: "Label printer", kind: "bluetooth", dpi: 203 }] });
const devices = await call("mutation", "relay:printers", { token: (await call("action", "auth:signIn", { email: editor, password, device: "Editor PC" })).token });
assert.equal(devices.length, 1);

// Passwords: change (other devices are signed out), and no email means no reset codes.
const other = await call("action", "auth:signIn", { email: owner, password, device: "Owner laptop" });
await fails(call("action", "auth:changePassword", { token: a.token, current: "wrong one", password: "a new password" }), "wrong_login");
await call("action", "auth:changePassword", { token: a.token, current: password, password: "a new password" });
await fails(call("query", "accounts:me", { token: other.token }), "signed_out");
await call("query", "accounts:me", { token: a.token });
await fails(call("action", "auth:signIn", { email: owner, password, device: "x" }), "wrong_login");
await call("action", "auth:signIn", { email: owner, password: "a new password", device: "x" });
await fails(call("action", "auth:requestReset", { email: owner }), "no_email");
await fails(call("action", "auth:resetPassword", { email: owner, code: "12345678", password: "whatever123" }), "bad_code");

// The owner's tools from the command line.
convex("run", "auth:setPasswordAdmin", JSON.stringify({ email: editor, password: "set by the owner" }));
await call("action", "auth:signIn", { email: editor, password: "set by the owner", device: "x" });
convex("run", "admin:setDisabled", JSON.stringify({ email: editor, disabled: true }));
await fails(call("action", "auth:signIn", { email: editor, password: "set by the owner", device: "x" }), "account_disabled");
convex("run", "admin:setDisabled", JSON.stringify({ email: editor, disabled: false }));
const accounts = JSON.parse(convex("run", "admin:accounts", "{}"));
assert.ok(accounts.some((x) => x.email === owner && x.role === "owner"));

// What the server tells the website and monitoring.
const site = url.replace(/:3210\b/, ":3211");
assert.equal((await (await fetch(`${site}/health`)).json()).edition, "community");
assert.equal((await (await fetch(`${site}/plans`)).json()).plans[0].id, "community");

// The tests after this one make accounts too.
setEnv("SIGNUPS", "open");
console.log("community server test passed");
