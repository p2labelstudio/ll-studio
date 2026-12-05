// End-to-end check of the sync service over its HTTP API, as the apps use it.
// Usage: node test/smoke.mjs   (CONVEX_URL, else the URL in .env.local; the server needs SIGNUPS=open)
import { readFileSync } from "node:fs";
import assert from "node:assert/strict";

const url = process.env.CONVEX_URL ?? /CONVEX(?:_SELF_HOSTED)?_URL=(\S+)/.exec(readFileSync(new URL("../.env.local", import.meta.url), "utf8"))[1];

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

const email = `smoke-${Date.now()}@example.com`;
const password = "correct horse battery";
const { token } = await call("action", "auth:signUp", { email, password, device: "smoke A" });
await fails(call("action", "auth:signUp", { email, password, device: "x" }), "email_taken");
await fails(call("action", "auth:signIn", { email, password: "wrong password", device: "x" }), "wrong_login");
await fails(call("action", "auth:signUp", { email: "nope", password, device: "x" }), "bad_email");
const second = await call("action", "auth:signIn", { email: email.toUpperCase(), password, device: "smoke B" });
assert.deepEqual((await call("query", "accounts:me", { token })).devices.sort(), ["smoke A", "smoke B"]);
await fails(call("query", "sync:pull", { token: "bogus", cursor: 0 }), "signed_out");

// Device A pushes a printer and a label stored as a file.
const uploadUrl = await call("mutation", "sync:uploadUrl", { token });
const bytes = new TextEncoder().encode(JSON.stringify({ version: 1, name: "Shelf", width: 50, height: 25, elements: [] }));
const up = await (await fetch(uploadUrl, { method: "POST", headers: { "Content-Type": "application/octet-stream" }, body: bytes })).json();
let r = await call("mutation", "sync:push", {
  token,
  docs: [
    { kind: "printer", id: "p1", updated: 1000, deleted: false, body: '{"name":"Office"}' },
    { kind: "template", id: "t1", updated: 1000, deleted: false, storageId: up.storageId },
    { kind: "nonsense", id: "x", updated: 1, deleted: false, body: "{}" },
  ],
});
assert.deepEqual(r.results.map((x) => x.status), ["ok", "ok", "invalid"]);

// Device B sees both and downloads the label.
let pulled = await call("query", "sync:pull", { token: second.token, cursor: 0 });
assert.equal(pulled.docs.length, 2);
assert.equal(pulled.more, false);
const label = pulled.docs.find((d) => d.kind === "template");
assert.equal(JSON.parse(await (await fetch(label.url)).text()).name, "Shelf");

// B's older edit loses; its newer one wins and A sees only that change.
r = await call("mutation", "sync:push", { token: second.token, docs: [{ kind: "printer", id: "p1", updated: 500, deleted: false, body: '{"name":"Old"}' }] });
assert.equal(r.results[0].status, "stale");
r = await call("mutation", "sync:push", { token: second.token, docs: [{ kind: "printer", id: "p1", updated: 2000, deleted: false, body: '{"name":"Warehouse"}' }] });
assert.equal(r.results[0].status, "ok");
const next = await call("query", "sync:pull", { token, cursor: pulled.cursor });
assert.equal(next.docs.length, 1);
assert.equal(JSON.parse(next.docs[0].body).name, "Warehouse");

// Deletions travel as tombstones.
await call("mutation", "sync:push", { token, docs: [{ kind: "template", id: "t1", updated: 3000, deleted: true }] });
pulled = await call("query", "sync:pull", { token: second.token, cursor: next.cursor });
assert.equal(pulled.docs[0].deleted, true);
assert.equal(pulled.docs[0].url, null);
const summary = await call("query", "sync:summary", { token });
assert.deepEqual(summary.counts, { printer: 1 });

await call("mutation", "accounts:signOut", { token: second.token });
await fails(call("query", "accounts:me", { token: second.token }), "signed_out");
let done = false;
while (!done) ({ done } = await call("mutation", "accounts:deleteAccount", { token }));
await fails(call("action", "auth:signIn", { email, password, device: "x" }), "wrong_login");
console.log("sync smoke test passed");
