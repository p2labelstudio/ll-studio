"use client";

import { useEffect, useRef, useState } from "react";
import { LabelMark } from "./LabelMark";

const targets = [
  { id: "phone", name: "Counter phone", printer: "LD0801", via: "Bluetooth", online: true },
  { id: "pc", name: "Warehouse PC", printer: "TSC TE210", via: "Windows driver", online: true },
  { id: "shop", name: "Shop PC", printer: "Brother QL-820NWB", via: "Windows driver", online: false },
] as const;

type Stage = "idle" | "sending" | "waiting" | "printing" | "done" | "queued";

export default function SendDemo() {
  const [target, setTarget] = useState<(typeof targets)[number]["id"]>("phone");
  const [stage, setStage] = useState<Stage>("idle");
  const timers = useRef<number[]>([]);
  const t = targets.find((x) => x.id === target)!;

  const clear = () => {
    timers.current.forEach((x) => window.clearTimeout(x));
    timers.current = [];
  };
  useEffect(() => clear, []);

  const choose = (id: (typeof targets)[number]["id"]) => {
    clear();
    setStage("idle");
    setTarget(id);
  };

  const send = () => {
    clear();
    setStage("sending");
    const at = (ms: number, s: Stage) => timers.current.push(window.setTimeout(() => setStage(s), ms));
    if (t.online) {
      at(1100, "waiting");
      at(2600, "printing");
      at(4300, "done");
    } else {
      at(1100, "queued");
    }
  };

  const pos = stage === "idle" ? 0 : stage === "sending" ? 0.5 : 1;
  const status =
    stage === "idle"
      ? "Choose where it prints, then send."
      : stage === "sending"
        ? "Sending to LL Studio…"
        : stage === "waiting"
          ? `Waiting for ${t.name}…`
          : stage === "printing"
            ? `Printing on ${t.printer}…`
            : stage === "queued"
              ? `${t.name} is offline. The job waits up to 30 minutes for LL Studio to open there.`
              : `Done. Printed on ${t.printer}.`;

  return (
    <div className="send" data-ui>
      <div className="send-pick" role="radiogroup" aria-label="Where should it print?">
        {targets.map((x) => (
          <button
            key={x.id}
            role="radio"
            aria-checked={x.id === target}
            className={x.id === target ? "on" : ""}
            onClick={() => choose(x.id)}
          >
            <span className={`dot${x.online ? " on" : ""}`} aria-hidden="true" />
            <span>
              <b>{x.name}</b>
              <small>
                {x.printer} · {x.online ? "online" : "offline"}
              </small>
            </span>
          </button>
        ))}
      </div>

      <div className="send-track" aria-hidden="true">
        <div className="send-node">
          <b>Your PC</b>
          <small>Designs the label</small>
        </div>
        <div className="send-line">
          <div
            className={`send-chip${stage === "done" ? " done" : ""}${stage === "queued" ? " held" : ""}`}
            style={{ ["--p" as string]: stage === "queued" ? 0.5 : pos }}
          >
            <LabelMark />
          </div>
        </div>
        <div className="send-node end">
          <b>{t.name}</b>
          <small>{t.printer}</small>
        </div>
      </div>

      <div className="send-foot">
        <p className="send-status" role="status" aria-live="polite">
          {status}
        </p>
        <button className="btn" onClick={send} disabled={stage === "sending" || stage === "waiting" || stage === "printing"}>
          {stage === "done" || stage === "queued" ? "Send again" : "Send label"}
        </button>
      </div>
      <p className="send-note">
        An illustration. In the app, changes upload within about 5 seconds and the receiving device checks in every 5 to 20 seconds.
      </p>
    </div>
  );
}
