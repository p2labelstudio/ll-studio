"use client";

import { useState } from "react";
import { TOUR } from "@/lib/site";

/** The tour on YouTube. Until someone presses play, only our own poster loads: no request to YouTube. */
export default function TourVideo() {
  const [playing, setPlaying] = useState(false);
  if (playing) {
    return (
      <iframe
        className="tour-video"
        src={`https://www.youtube-nocookie.com/embed/${TOUR.id}?autoplay=1&rel=0`}
        title="A 55-second tour of LL Studio"
        width={1920}
        height={1080}
        allow="autoplay; encrypted-media; picture-in-picture; fullscreen"
        allowFullScreen
      />
    );
  }
  return (
    <button type="button" className="tour-video tour-poster" onClick={() => setPlaying(true)} aria-label="Play the 55-second tour of LL Studio (YouTube)">
      {/* eslint-disable-next-line @next/next/no-img-element */}
      <img src="/media/ll-studio-tour.jpg" width={1280} height={720} alt="" loading="lazy" decoding="async" />
      <span className="tour-play" aria-hidden="true">
        <svg viewBox="0 0 24 24" width="40" height="40" focusable="false">
          <path d="M8 5v14l11-7z" fill="currentColor" />
        </svg>
      </span>
    </button>
  );
}
