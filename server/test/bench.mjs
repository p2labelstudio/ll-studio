// Latency of the calls the apps make most, against any LL Studio server (self-hosted
// Convex, or anything speaking the same HTTP API).
// Usage: node test/bench.mjs <server url> [rounds]   (the server needs SIGNUPS=open; it makes throwaway accounts)
const url = process.argv[2];
const rounds = Number(process.argv[3] ?? 40);
if (!url) throw new Error("Give the server URL");

// Server-side time, when the server reports it (Server-Timing: app;dur=N), per call name.
const serverMs = {};
let current = "";

async function call(type, path, args) {
  const r = await fetch(`${url}/api/${type}`, { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify({ path, args, format: "json" }) });
  const dur = /app;dur=([\d.]+)/.exec(r.headers.get("server-timing") ?? "")?.[1];
  if (dur && current) (serverMs[current] ??= []).push(Number(dur));
  const j = await r.json();
  if (j.status !== "success") throw new Error(typeof j.errorData === "string" ? j.errorData : (j.errorMessage ?? j.code ?? "error"));
  return j.value;
}

async function timed(fn, name = "") {
  current = name;
  const t = performance.now();
  await fn();
  return performance.now() - t;
}

function summary(name, ms) {
  const s = [...ms].sort((a, b) => a - b);
  const q = (p) => s[Math.min(s.length - 1, Math.floor(p * s.length))];
  return { name, n: s.length, p50: +q(0.5).toFixed(1), p95: +q(0.95).toFixed(1), max: +s[s.length - 1].toFixed(1) };
}

const email = `bench-${Date.now()}@example.com`;
const password = "correct horse battery";
const { token } = await call("action", "auth:signUp", { email, password, device: "bench A" });
const results = { signIn: [], push25: [], pull: [], status: [], publish: [], concurrent10: [] };
let updated = 1000;
let failures = 0;
const body = JSON.stringify({ name: "Bench printer", address: "192.168.1.50", language: "tspl", dpi: 203, padding: "x".repeat(400) });

for (let i = 0; i < rounds; i++) {
  // Each sign-in is a new device; sign it out again (an account keeps 20 at most).
  let fresh;
  results.signIn.push(await timed(async () => (fresh = await call("action", "auth:signIn", { email, password, device: `bench ${i}` })), "signIn"));
  current = "";
  await call("mutation", "accounts:signOut", { token: fresh.token });
  const docs = Array.from({ length: 25 }, (_, k) => ({ kind: "printer", id: `p${k}`, updated: ++updated, deleted: false, body }));
  results.push25.push(await timed(() => call("mutation", "sync:push", { token, docs }), "push25"));
  results.pull.push(await timed(() => call("query", "sync:pull", { token, cursor: 0, limit: 50 }), "pull"));
  results.status.push(await timed(() => call("mutation", "plan:status", { token }), "status"));
  results.publish.push(await timed(() => call("mutation", "relay:publish", { token, platform: "windows", printers: [{ id: "w1", name: "Desk", kind: "windows", dpi: 203 }] }), "publish"));
  current = "";
  // Ten devices of one account uploading at once: every upload bumps the account's
  // revision, so a backend that retries optimistically may give up on some.
  results.concurrent10.push(
    await timed(async () => {
      const settled = await Promise.allSettled(
        Array.from({ length: 10 }, (_, k) => call("mutation", "sync:push", { token, docs: [{ kind: "printer", id: `c${k}`, updated: ++updated, deleted: false, body }] })),
      );
      failures += settled.filter((x) => x.status === "rejected").length;
    }),
  );
}

let done = false;
while (!done) ({ done } = await call("mutation", "accounts:deleteAccount", { token }));
const table = Object.entries(results).map(([name, ms]) => {
  const row = summary(name, ms);
  // When the server reports its own time, show it beside the round trip.
  if (serverMs[name]) row.serverP50 = summary(name, serverMs[name]).p50;
  return row;
});
console.log(JSON.stringify({ url, rounds, results: table, concurrentFailures: `${failures} of ${rounds * 10}` }));
console.table(table);
