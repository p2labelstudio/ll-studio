import type { MetadataRoute } from "next";

export const dynamic = "force-static";

// Lets phones add the site to the home screen with the LL Studio icon.
export default function manifest(): MetadataRoute.Manifest {
  return {
    name: "LL Studio",
    short_name: "LL Studio",
    description: "Design labels once, print them from anywhere.",
    start_url: "/",
    display: "browser",
    background_color: "#000000",
    theme_color: "#000000",
    icons: [
      { src: "/icon-192.png", sizes: "192x192", type: "image/png" },
      { src: "/icon-512.png", sizes: "512x512", type: "image/png" },
      { src: "/maskable-512.png", sizes: "512x512", type: "image/png", purpose: "maskable" },
    ],
  };
}
