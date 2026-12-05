import type { Metadata } from "next";
import Code from "@/components/Code";

export const metadata: Metadata = {
  title: "Reach your server from anywhere",
  description: "Use your LL Studio server away from home or the shop: Tailscale, a Cloudflare Tunnel, or HTTPS behind Caddy.",
};

export default function Remote() {
  return (
    <>
      <h1>Reach it from anywhere</h1>
      <p className="docs-lead">
        On the same network everything works out of the box. To use the server from a phone on mobile data or another site, pick one of
        these. None needs a port opened on your router.
      </p>

      <h2>Tailscale (easiest)</h2>
      <p>
        Install <a href="https://tailscale.com/download">Tailscale</a> on the server and on each device, signed in to the same account.
        Then use the server&rsquo;s Tailscale address everywhere:
      </p>
      <Code label="Tailscale addresses in .env">{`PUBLIC_URL=http://100.64.12.34:3210
PUBLIC_SITE_URL=http://100.64.12.34:3211`}</Code>
      <p>Traffic between your devices is encrypted by Tailscale; nobody else can reach the server.</p>

      <h2>Cloudflare Tunnel</h2>
      <p>
        Gives the server public HTTPS addresses on your own domain. With{" "}
        <a href="https://developers.cloudflare.com/cloudflare-one/connections/connect-networks/">cloudflared</a> installed and a tunnel
        created, route two hostnames to the server:
      </p>
      <Code label="Cloudflare Tunnel ingress (config.yml)">{`ingress:
  - hostname: labels.example.com
    service: http://localhost:3210
  - hostname: labels-site.example.com
    service: http://localhost:3211
  - service: http_status:404`}</Code>
      <Code label="Tunnel addresses in .env">{`PUBLIC_URL=https://labels.example.com
PUBLIC_SITE_URL=https://labels-site.example.com`}</Code>

      <h2>A reverse proxy with HTTPS</h2>
      <p>
        If the machine already has a public address, put <a href="https://caddyserver.com/docs/install">Caddy</a> in front: it fetches
        certificates by itself.
      </p>
      <Code label="Caddyfile">{`labels.example.com {
  reverse_proxy localhost:3210
}
labels-site.example.com {
  reverse_proxy localhost:3211
}`}</Code>
      <p>
        Set <code>PUBLIC_URL</code> and <code>PUBLIC_SITE_URL</code> to the two https addresses, run <code>docker compose up -d</code>, and
        sign the apps in with <code>https://labels.example.com</code>.
      </p>
    </>
  );
}
