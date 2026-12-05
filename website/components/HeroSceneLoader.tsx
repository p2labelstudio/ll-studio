"use client";

import dynamic from "next/dynamic";

const HeroScene = dynamic(() => import("./HeroScene"), {
  ssr: false,
  loading: () => <div className="hero-canvas" aria-hidden="true" />,
});

export default function HeroSceneLoader() {
  return <HeroScene />;
}
