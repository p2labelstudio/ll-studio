// The team's workspace (convex/workspace.ts): items are shared by default, restricting hides
// them, deletions can be restored, joining and leaving move what they should, printers on a
// teammate's device print, and apps from before the workspace keep up.
// Usage: node test/workspace.mjs [url]   (a disposable server with open sign-ups)
import { readFileSync } from "node:fs";
import assert from "node:assert/strict";

const url = process.argv[2] ?? process.env.CONVEX_URL ?? /CONVEX(?:_SELF_HOSTED)?_URL=(\S+)/.exec(readFileSync(new URL("../.env.local", import.meta.url), "utf8"))[1];

async function call(type, path, args) {
  const r = await fetch(`${url}/api/${type}`, { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify({ path, args, format: "json" }) });
  const j = await r.json();
  if (j.status !== "success") throw new Error(typeof j.errorData === "string" ? j.errorData : j.errorMessage);
  return j.value;
}
const fails = async (p, code) => assert.equal(await p.then(() => "ok", (e) => e.message), code);
const stamp = Date.now();
const address = (who) => `${who}-${stamp}@example.com`;
const signUp = async (who) => (await call("action", "auth:signUp", { email: address(who), password: "correct horse battery", device: `${who} PC` })).token;
const signIn = async (who, device) => (await call("action", "auth:signIn", { email: address(who), password: "correct horse battery", device })).token;

async function open(token) {
  for (let i = 0; i < 100; i++) {
    const o = await call("mutation", "workspace:open", { token });
    if (!o.more) return o;
  }
  throw new Error("open never finished");
}
async function pull(token, cursor = 0) {
  const docs = [];
  for (;;) {
    const r = await call("query", "workspace:pull", { token, cursor, limit: 20 });
    docs.push(...r.docs);
    cursor = r.cursor;
    if (!r.more) return { docs, cursor, scope: r.scope };
  }
}
const live = async (token) => (await pull(token)).docs.filter((d) => !d.deleted).map((d) => `${d.kind}/${d.id}`).sort();
const push = async (token, ...docs) => {
  const { scope } = await open(token);
  return (await call("mutation", "workspace:push", { token, scope, docs })).results;
};
const label = (id, name, updated, extra = {}) => ({ kind: "template", id, updated, deleted: false, body: JSON.stringify({ name }), ...extra });
async function upload(token, text) {
  const to = await call("mutation", "sync:uploadUrl", { token });
  return (await (await fetch(to, { method: "POST", headers: { "Content-Type": "application/octet-stream" }, body: text })).json()).storageId;
}
async function invite(owner, token, who, role = "editor") {
  const i = await call("mutation", "team:invite", { token: owner, email: address(who), role });
  await call("mutation", "team:join", { token, code: i.code });
}

// ---- what an account synced before the workspace becomes the team's
const owner = await signUp("owner");
const file = await upload(owner, JSON.stringify({ name: "Stored as a file", elements: [{ text: "{{Price}}" }] }));
const old = [label("old-1", "Old label", 1000), { kind: "template", id: "old-file", updated: 1000, deleted: false, storageId: file }];
for (let i = 0; i < 48; i++) old.push({ kind: "history", id: `h${i}`, updated: 1000, deleted: false, body: "{}" });
await call("mutation", "sync:push", { token: owner, docs: old });
await call("mutation", "sync:push", { token: owner, docs: [
  { kind: "printer", id: "pr1", updated: 1000, deleted: false, body: '{"name":"Counter","link":"Tcp","address":"192.168.1.5"}' },
  { kind: "data", id: "stock.csv", updated: 1000, deleted: false, body: '{"name":"stock.csv"}' },
  { kind: "settings", id: "app", updated: 1000, deleted: false, body: '{"theme":"dark"}' },
  { kind: "template", id: "old-gone", updated: 1000, deleted: true },
] });
const first = await open(owner);
assert.equal(first.team, false);
const ALL = ["data/stock.csv", "printer/pr1", "template/old-1", "template/old-file"];
assert.deepEqual(await live(owner), ALL);
const own = await call("query", "sync:pull", { token: owner, cursor: 0, limit: 100, own: true });
assert.ok(own.docs.length === 49 && own.docs.every((d) => d.kind === "history" || d.kind === "settings"), "history and settings stay personal");
assert.equal((await call("query", "sync:summary", { token: owner })).counts.template, 2);

// ---- a new member brings theirs, and everyone sees everything
const editor = await signUp("editor");
await push(editor, label("ed-1", "Editor's label", 2000));
await invite(owner, editor, "editor");
const joined = await open(editor);
assert.equal(joined.team, true);
assert.notEqual(joined.scope, first.scope);
ALL.push("template/ed-1");
ALL.sort();
assert.deepEqual(await live(editor), ALL);
assert.deepEqual(await live(owner), ALL);
const got = (await pull(editor)).docs.find((d) => d.id === "old-file");
assert.match(await (await fetch(got.url)).text(), /Stored as a file/);

// ---- saving: conflicts, repeats, an outdated scope
let [r] = await push(editor, label("old-1", "Edited by the editor", 3000));
assert.equal(r.status, "ok");
const before = r.rev;
[r] = await push(owner, label("old-1", "On top of an unseen change", 4000, { base: before - 1 }));
assert.equal(r.status, "conflict");
[r] = await push(owner, label("old-1", "Older", 2500));
assert.equal(r.status, "stale");
[r] = await push(owner, label("old-1", "Edited by the editor", 3000));
assert.deepEqual([r.status, r.rev], ["ok", before], "the same change again writes nothing");
[r] = await push(owner, { kind: "template", id: "old-1", updated: 3000, deleted: true });
assert.equal(r.status, "stale", "a deletion no newer than the label deletes nothing");
await fails(call("mutation", "workspace:push", { token: editor, scope: first.scope, docs: [] }), "scope");

// ---- an app from before the workspace: gets a teammate's edit, and its own reach the team
let legacy = await call("query", "sync:pull", { token: owner, cursor: 0, limit: 100 });
assert.match(legacy.docs.find((d) => d.id === "old-1").body, /Edited by the editor/);
await call("mutation", "sync:push", { token: owner, docs: [label("old-1", "From an old app", 5000), label("old-2", "New from an old app", 5000)] });
assert.ok((await live(editor)).includes("template/old-2"));
assert.match((await pull(editor)).docs.find((d) => d.id === "old-1").body, /From an old app/);

// ---- restricting: only owners and admins may, and it hides the item at once
await fails(call("query", "workspace:items", { token: editor }), "role");
await fails(call("mutation", "workspace:setAccess", { token: editor, kind: "template", id: "old-1", access: [] }), "role");
const seen = (await pull(editor)).cursor;
await call("mutation", "workspace:setAccess", { token: owner, kind: "template", id: "old-1", access: [] });
let news = (await pull(editor, seen)).docs;
assert.deepEqual(news.map((d) => [d.id, d.deleted, d.gone, d.body, d.by]), [["old-1", true, true, null, null]]);
assert.ok((await live(owner)).includes("template/old-1"), "owners always see it");
[r] = await push(editor, label("old-1", "Still trying", 9000));
assert.equal(r.status, "hidden");
assert.ok(!(await call("query", "library:pull", { token: editor, cursor: 0 })).docs.some((d) => d.id === "old-1"));
const shared = await call("query", "workspace:items", { token: owner });
const me = shared.people.find((p) => p.email === address("editor"));
assert.deepEqual(shared.items.find((i) => i.id === "old-1").access, []);
assert.equal(shared.items.find((i) => i.id === "old-file").name, "Stored as a file", "a label stored as a file has its name");
await call("mutation", "workspace:setAccess", { token: owner, kind: "template", id: "old-1", access: [me.id, "not-a-member"] });
assert.ok((await live(editor)).includes("template/old-1"), "chosen people see it");
await call("mutation", "workspace:setAccess", { token: owner, kind: "template", id: "old-1", access: null });
assert.equal((await call("query", "workspace:items", { token: owner })).items.find((i) => i.id === "old-1").access, null);

// ---- deleting goes to the trash; an owner restores it, file and all
[r] = await push(editor, { kind: "template", id: "old-file", updated: 6000, deleted: true });
assert.equal(r.status, "ok");
assert.ok(!(await live(owner)).includes("template/old-file"));
await fails(call("mutation", "workspace:restore", { token: editor, kind: "template", id: "old-file" }), "role");
const trash = (await call("query", "workspace:items", { token: owner })).deleted;
assert.deepEqual(trash.map((d) => [d.id, d.name, d.by]), [["old-file", "Stored as a file", address("editor")]]);
await call("mutation", "workspace:restore", { token: owner, kind: "template", id: "old-file" });
const back = (await pull(editor)).docs.find((d) => d.id === "old-file");
assert.match(await (await fetch(back.url)).text(), /Stored as a file/);
// An owner deletes from the website; it waits in the trash the same way.
await fails(call("mutation", "workspace:remove", { token: editor, kind: "data", id: "stock.csv" }), "role");
await call("mutation", "workspace:remove", { token: owner, kind: "data", id: "stock.csv" });
assert.ok(!(await live(editor)).includes("data/stock.csv"));
await call("mutation", "workspace:restore", { token: owner, kind: "data", id: "stock.csv" });
assert.ok((await live(editor)).includes("data/stock.csv"));
// Taken out of the cloud: the person who did it keeps it, others lose it.
await push(editor, { kind: "template", id: "ed-1", updated: 7000, deleted: true, keep: true });
assert.equal((await pull(editor)).docs.find((d) => d.id === "ed-1").keep, true);
assert.equal((await pull(owner)).docs.find((d) => d.id === "ed-1").keep, false);

// ---- printing on a teammate's printer, unless it is restricted
const shop = await signIn("owner", "Shop PC");
await call("mutation", "relay:publish", { token: shop, platform: "windows", printers: [
  { id: "Zebra ZD220", name: "Zebra ZD220", kind: "windows", dpi: 203 },
  { id: "tcp://192.168.1.5:9100", name: "Counter", kind: "network", dpi: 203 },
] });
let [device] = await call("mutation", "relay:printers", { token: editor });
assert.equal(device.device, `Shop PC (owner-${stamp})`);
assert.equal(device.printers.length, 2);
const send = async (printer) => call("mutation", "relay:send", { token: editor, host: device.host, printer, storageId: await upload(editor, "{}"), name: "Shelf", labels: 1, options: "{}" });
const job = await send("Zebra ZD220");
const waiting = await call("mutation", "relay:publish", { token: shop, platform: "windows", printers: [{ id: "Zebra ZD220", name: "Zebra ZD220", kind: "windows", dpi: 203 }, { id: "tcp://192.168.1.5:9100", name: "Counter", kind: "network", dpi: 203 }] });
assert.equal(waiting.jobs[0].id, job.id);
assert.equal(waiting.busy, true);
await call("mutation", "relay:claim", { token: shop, id: job.id });
await call("mutation", "relay:finish", { token: shop, id: job.id, ok: true, message: "Printed" });
assert.equal((await call("query", "relay:job", { token: editor, id: job.id })).status, "done");
const usb = (await call("query", "workspace:items", { token: owner })).items.find((i) => i.kind === "device" && i.name.startsWith("Zebra"));
assert.equal(usb.name, "Zebra ZD220 on Shop PC");
await call("mutation", "workspace:setAccess", { token: owner, kind: "device", id: usb.id, access: [] });
[device] = await call("mutation", "relay:printers", { token: editor });
assert.deepEqual(device.printers.map((p) => p.name), ["Counter"]);
await fails(send("Zebra ZD220"), "That printer is no longer offered by the other device.");
// Restricting the saved network printer also covers it where a PC offers it.
await call("mutation", "workspace:setAccess", { token: owner, kind: "printer", id: "pr1", access: [] });
assert.equal((await call("mutation", "relay:printers", { token: editor })).length, 0);
await call("mutation", "workspace:setAccess", { token: owner, kind: "device", id: usb.id, access: null });
await call("mutation", "workspace:setAccess", { token: owner, kind: "printer", id: "pr1", access: null });

// ---- someone outside the team gets nothing
const stranger = await signUp("stranger");
assert.deepEqual(await live(stranger), []);
assert.equal((await call("mutation", "relay:printers", { token: stranger })).length, 0);
await fails(call("mutation", "relay:send", { token: stranger, host: device.host, printer: "Counter", storageId: await upload(stranger, "{}"), name: "x", labels: 1, options: "{}" }), "That printer is no longer offered by the other device.");

// ---- removed from the team: back to their own labels; the team keeps its own
await call("mutation", "team:remove", { token: owner, userId: me.id });
const home = await open(editor);
assert.notEqual(home.scope, joined.scope);
assert.deepEqual(await live(editor), ["template/ed-1"]);
assert.equal((await call("mutation", "relay:printers", { token: editor })).length, 0);
assert.ok((await live(owner)).includes("template/old-2"));

// ---- deleting an account leaves the files the team still uses
const temp = await signUp("temp");
const theirs = await upload(temp, JSON.stringify({ name: "Left behind" }));
await call("mutation", "sync:push", { token: temp, docs: [{ kind: "template", id: "left", updated: 1, deleted: false, storageId: theirs }] });
await invite(owner, temp, "temp");
await open(temp);
while (!(await call("mutation", "accounts:deleteAccount", { token: temp })).done);
const left = (await pull(owner)).docs.find((d) => d.id === "left");
assert.match(await (await fetch(left.url)).text(), /Left behind/);

console.log("workspace test passed");
