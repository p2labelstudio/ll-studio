"use client";

import { useEffect, useRef, useState } from "react";
import { track } from "@/components/Analytics";

const YT = "https://www.youtube-nocookie.com";
const MARKS = [25, 50, 75];

/** The player's state (1 playing, 0 ended) and how far in it is, from one of its messages. */
function playerUpdate(raw: unknown): { state?: number; percent?: number } | null {
  if (typeof raw !== "string") return null;
  let m: { event?: string; info?: unknown };
  try {
    m = JSON.parse(raw);
  } catch {
    return null; // Not the player's JSON.
  }
  if (m.event === "onStateChange" && typeof m.info === "number") return { state: m.info };
  const info = (m.info ?? {}) as { currentTime?: number; duration?: number; playerState?: number };
  const percent = info.currentTime && info.duration ? (info.currentTime / info.duration) * 100 : undefined;
  return { state: info.playerState, percent };
}

/**
 * How much of the video is watched: play, 25/50/75% and the end, once each. The player reports
 * its time through postMessage once asked (enablejsapi), so YouTube's own script never loads.
 */
function useWatchProgress(frame: React.RefObject<HTMLIFrameElement | null>, name: string, on: boolean) {
  useEffect(() => {
    if (!on) return;
    const seen = new Set<string>();
    const once = (event: string, data: Record<string, unknown> = {}) => {
      const key = `${event}:${String(data.percent ?? "")}`;
      if (seen.has(key)) return;
      seen.add(key);
      track(event, { video: name, ...data });
    };
    const onMessage = (e: MessageEvent) => {
      if (e.origin !== YT || e.source !== frame.current?.contentWindow) return;
      const p = playerUpdate(e.data);
      if (p?.state === 1) once("video_play");
      if (p?.state === 0) once("video_complete");
      for (const mark of MARKS) if ((p?.percent ?? 0) >= mark) once("video_progress", { percent: mark });
    };
    addEventListener("message", onMessage);
    return () => removeEventListener("message", onMessage);
  }, [frame, name, on]);
}

/**
 * One of our videos on YouTube. Until someone presses play, only our own poster loads: no
 * request to YouTube. `name` tells the videos apart in the analytics.
 */
export default function YouTubeVideo({ id, name, title, poster }: { id: string; name: string; title: string; poster: string }) {
  const [playing, setPlaying] = useState(false);
  const frame = useRef<HTMLIFrameElement>(null);
  useWatchProgress(frame, name, playing);
  if (playing) {
    return (
      <iframe
        ref={frame}
        className="tour-video"
        src={`${YT}/embed/${id}?autoplay=1&rel=0&enablejsapi=1&origin=${encodeURIComponent(location.origin)}`}
        title={title}
        width={1920}
        height={1080}
        allow="autoplay; encrypted-media; picture-in-picture; fullscreen"
        allowFullScreen
        // Ask the player to report its state and time to this page.
        onLoad={(e) => e.currentTarget.contentWindow?.postMessage(JSON.stringify({ event: "listening", id: name, channel: "widget" }), YT)}
      />
    );
  }
  return (
    <button type="button" className="tour-video tour-poster" onClick={() => setPlaying(true)} aria-label={`Play the video: ${title} (YouTube)`}>
      {/* eslint-disable-next-line @next/next/no-img-element */}
      <img src={poster} width={1280} height={720} alt="" loading="lazy" decoding="async" />
      <span className="tour-play" aria-hidden="true">
        <svg viewBox="0 0 24 24" width="40" height="40" focusable="false">
          <path d="M8 5v14l11-7z" fill="currentColor" />
        </svg>
      </span>
    </button>
  );
}
