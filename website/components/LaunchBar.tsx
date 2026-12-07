"use client";

import { useEffect, useState } from "react";
import { LAUNCH } from "@/lib/site";

const KEY = "ll-launch-bar-closed";

/** A small bar at the bottom of the screen on Product Hunt launch day only. It never blocks the page and closes for the session. */
export default function LaunchBar() {
  const [show, setShow] = useState(false);

  // Decided in the browser, after the static page loads: the build cannot know today's date.
  useEffect(() => {
    const now = Date.now();
    if (now < Date.parse(LAUNCH.from) || now >= Date.parse(LAUNCH.to)) return;
    let closed = false;
    try {
      closed = sessionStorage.getItem(KEY) === "1";
    } catch {
      // Storage blocked (private mode): show the bar; closing it still works for this page.
    }
    setShow(!closed);
  }, []);

  if (!show) return null;
  const close = () => {
    setShow(false);
    try {
      sessionStorage.setItem(KEY, "1");
    } catch {
      // Storage blocked: the bar stays closed until the next page.
    }
  };
  return (
    <aside className="launch-bar" aria-label="Product Hunt launch">
      <p>
        <b>We&apos;re live on Product Hunt today.</b>{" "}
        <a href={LAUNCH.url} data-track="cta_click" data-track-props='{"label":"product_hunt","location":"launch_bar"}'>
          Come say hello
        </a>
      </p>
      <button type="button" onClick={close}>
        Close
      </button>
    </aside>
  );
}
