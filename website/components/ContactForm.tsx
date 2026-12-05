"use client";

import { useSearchParams } from "next/navigation";
import { useState } from "react";

const TO = process.env.NEXT_PUBLIC_CONTACT_EMAIL ?? "hello@p2label.com";

const topics: Record<string, string> = {
  sales: "Buying LL Studio",
  enterprise: "Enterprise and organisations",
  support: "Help with the app",
  printers: "Printer support",
  early: "Early access to the apps",
  other: "Something else",
};

export default function ContactForm() {
  const params = useSearchParams();
  const initial = params.get("topic");
  const [topic, setTopic] = useState(initial && topics[initial] ? initial : "sales");
  const [name, setName] = useState("");
  const [email, setEmail] = useState("");
  const [msg, setMsg] = useState("");

  const onSubmit = (e: React.FormEvent) => {
    e.preventDefault();
    const subject = `LL Studio: ${topics[topic]}`;
    const body = `${msg}\n\n${name}\n${email}`;
    window.location.href = `mailto:${TO}?subject=${encodeURIComponent(subject)}&body=${encodeURIComponent(body)}`;
  };

  return (
    <form className="form" onSubmit={onSubmit}>
      <label>
        What is it about?
        <select value={topic} onChange={(e) => setTopic(e.target.value)}>
          {Object.entries(topics).map(([k, v]) => (
            <option key={k} value={k}>
              {v}
            </option>
          ))}
        </select>
      </label>
      <label>
        Your name
        <input value={name} onChange={(e) => setName(e.target.value)} autoComplete="name" required />
      </label>
      <label>
        Email
        <input type="email" value={email} onChange={(e) => setEmail(e.target.value)} autoComplete="email" required />
      </label>
      <label>
        Message
        <textarea value={msg} onChange={(e) => setMsg(e.target.value)} required />
      </label>
      <div>
        <button className="btn" type="submit">
          Write to us
        </button>
      </div>
    </form>
  );
}
