/** @type {import('next').NextConfig} */
const nextConfig = {
  reactStrictMode: true,
  poweredByHeader: false,
  // Plain files (out/): served by Cloudflare (wrangler.jsonc) or any static host. The
  // visitor's country (/api/geo, for prices in rupees) comes from worker/index.ts there.
  output: "export",
};

export default nextConfig;
