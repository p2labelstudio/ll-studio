// End-to-end check of printing through another device (convex/relay.ts), with a
// throwaway account that is deleted afterwards. Usage: node tools/relay-smoke.mjs <deployment url>
const base = process.argv[2];
if (!base) throw new Error("Give the deployment URL");

async function call(kind, path, args) {
  const r = await fetch(`${base}/api/${kind}`, { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ path, args, format: "json" }) });
  const j = await r.json();
  if (j.status !== "success") throw new Error(`${path}: ${j.errorMessage ?? JSON.stringify(j)}`);
  return j.value;
}
const check = (ok, what) => {
  if (!ok) throw new Error(`FAILED: ${what}`);
  console.log(`ok  ${what}`);
};

const email = `relay-smoke-${Date.now()}@example.com`;
const password = "smoke-test-password";
const pc = (await call("action", "auth:signUp", { email, password, device: "PC TEST" })).token;
const phone = (await call("action", "auth:signIn", { email, password, device: "Phone TEST" })).token;
try {
  // The PC offers its printer; the phone sees it.
  const first = await call("mutation", "relay:publish", { token: pc, platform: "windows", printers: [{ id: "4B", name: "4BARCODE", kind: "windows", dpi: 203 }] });
  check(first.jobs.length === 0, "host starts with no jobs");
  const devices = await call("mutation", "relay:printers", { token: phone });
  check(devices.length === 1 && devices[0].device === "PC TEST" && devices[0].online && devices[0].printers[0].id === "4B", "phone lists the PC's printer, online");
  check((await call("mutation", "relay:printers", { token: pc })).length === 0, "the PC does not list its own printers");
  const busy = await call("mutation", "relay:publish", { token: pc, platform: "windows", printers: [{ id: "4B", name: "4BARCODE", kind: "windows", dpi: 203 }] });
  check(busy.busy === true, "host is told to check in often once someone looks");

  // The phone sends a label.
  const upload = await call("mutation", "sync:uploadUrl", { token: phone });
  const label = JSON.stringify({ name: "Smoke", elements: [] });
  const stored = await (await fetch(upload, { method: "POST", headers: { "content-type": "application/json" }, body: label })).json();
  const sent = await call("mutation", "relay:send", { token: phone, host: devices[0].host, printer: "4B", storageId: stored.storageId, name: "Smoke", labels: 3, options: JSON.stringify({ pages: [0, 1, 2], copies: 1 }) });
  check(sent.online && sent.device === "PC TEST", "job sent to an online host");
  check((await call("query", "relay:job", { token: phone, id: sent.id })).status === "queued", "job is queued");

  // The PC picks it up, fetches the label and finishes it.
  const poll = await call("mutation", "relay:publish", { token: pc, platform: "windows", printers: [{ id: "4B", name: "4BARCODE", kind: "windows", dpi: 203 }] });
  check(poll.jobs.length === 1 && poll.jobs[0].from === "Phone TEST" && poll.jobs[0].labels === 3, "host receives the job");
  const claimed = await call("mutation", "relay:claim", { token: pc, id: poll.jobs[0].id });
  check((await (await fetch(claimed.url)).text()) === label, "host downloads the same label");
  check(JSON.parse(claimed.options).copies === 1, "options travel with it");
  check((await call("mutation", "relay:claim", { token: pc, id: poll.jobs[0].id })) === null, "a job is claimed only once");
  let refused = false;
  try { await call("mutation", "relay:claim", { token: phone, id: poll.jobs[0].id }); } catch { refused = true; }
  check(refused, "only the host may claim it");
  check((await call("query", "relay:job", { token: phone, id: sent.id })).status === "printing", "sender sees it printing");
  await call("mutation", "relay:finish", { token: pc, id: poll.jobs[0].id, ok: true, message: "Sent 3 labels to 4BARCODE" });
  const done = await call("query", "relay:job", { token: phone, id: sent.id });
  check(done.status === "done" && done.message === "Sent 3 labels to 4BARCODE", "sender sees it done with the host's message");

  // Cancelling, and a printer that went away.
  const up2 = await call("mutation", "sync:uploadUrl", { token: phone });
  const s2 = await (await fetch(up2, { method: "POST", body: label })).json();
  const second = await call("mutation", "relay:send", { token: phone, host: devices[0].host, printer: "4B", storageId: s2.storageId, name: "Smoke 2", labels: 1, options: "{}" });
  await call("mutation", "relay:cancel", { token: phone, id: second.id });
  check((await call("query", "relay:job", { token: phone, id: second.id })).status === "cancelled", "sender can cancel a queued job");
  await call("mutation", "relay:publish", { token: pc, platform: "windows", printers: [] });
  check((await call("mutation", "relay:printers", { token: phone })).length === 0, "a host with no printers is not listed");

  // Signing out withdraws the host.
  await call("mutation", "relay:publish", { token: pc, platform: "windows", printers: [{ id: "4B", name: "4BARCODE", kind: "windows", dpi: 203 }] });
  await call("mutation", "accounts:signOut", { token: pc });
  check((await call("mutation", "relay:printers", { token: phone })).length === 0, "signing out removes its printers");
} finally {
  while (!(await call("mutation", "accounts:deleteAccount", { token: phone })).done) {}
  console.log("throwaway account deleted");
}
