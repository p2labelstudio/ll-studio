import type { Metadata } from "next";
import Link from "next/link";
import Code from "@/components/Code";
import { REPO } from "@/lib/site";

export const metadata: Metadata = {
  title: "Install the server",
  description: "Install the LL Studio community server with Docker in five minutes: two files, one setup command, then the first account.",
};

const RAW = REPO.replace("https://github.com/", "https://raw.githubusercontent.com/") + "/main/server/docker";

export default function InstallServer() {
  return (
    <>
      <h1>Install the server</h1>
      <p className="docs-lead">
        The community server keeps your devices in sync, passes print jobs between them and holds your team&rsquo;s shared library. It runs
        on self-hosted Convex, an open-source backend, in Docker.
      </p>

      <h2>What you need</h2>
      <ul>
        <li>A computer that stays on: a spare PC, a NAS, a Raspberry Pi 4 or 5 (64-bit), or a small cloud server. 1 GB of free memory is plenty.</li>
        <li>
          Docker: <a href="https://docs.docker.com/desktop/">Docker Desktop</a> on Windows and macOS,{" "}
          <a href="https://docs.docker.com/engine/install/">Docker Engine</a> on Linux.
        </li>
        <li>Ports 3210 and 3211 reachable from your devices (on the same network, nothing to open on your router).</li>
      </ul>

      <h2>1. Get the two files</h2>
      <p>Make a folder for the server and download the Compose file and the setup script into it.</p>
      <Code label="Download on Linux, macOS or a Raspberry Pi">{`mkdir llstudio-server && cd llstudio-server
curl -fsSLO ${RAW}/docker-compose.yml
curl -fsSLO ${RAW}/setup.sh`}</Code>
      <Code label="Download on Windows (PowerShell)">{`mkdir llstudio-server; cd llstudio-server
iwr ${RAW}/docker-compose.yml -OutFile docker-compose.yml
iwr ${RAW}/setup.ps1 -OutFile setup.ps1`}</Code>
      <p>
        Prefer the whole source? <code>git clone {REPO}</code> and work in <code>ll-studio/server/docker</code> instead; everything below is
        the same.
      </p>

      <h2>2. Make the server&rsquo;s key (once)</h2>
      <Code label="Setup on Linux, macOS or a Raspberry Pi">{`sh setup.sh`}</Code>
      <Code label="Setup on Windows (PowerShell)">{`.\\setup.ps1`}</Code>
      <p>
        This writes <code>.env</code> with the secret your server&rsquo;s admin key is made from, and the address your devices will use (this
        machine&rsquo;s network address). <b>Keep <code>.env</code> private and backed up</b>: whoever has it controls the server.
      </p>

      <h2>3. Start it</h2>
      <Code label="Start the server">{`docker compose up -d`}</Code>
      <p>
        Docker pulls two images: the Convex backend and <code>ghcr.io/p2labelstudio/ll-studio-server</code>, which installs the LL Studio
        functions into it and stops. Check that it finished:
      </p>
      <Code label="See the install step's output">{`docker compose logs deploy`}</Code>
      <p>
        The last line says <code>LL Studio server is ready.</code>
      </p>

      <h2>4. Make the first account</h2>
      <p>
        In LL Studio, open the account page, choose <b>Your own server</b> and enter the address setup printed, for example{" "}
        <code>http://192.168.1.20:3210</code>. Create an account: <b>the first account becomes the server&rsquo;s owner</b>. After that only
        people you invite (in the app: Account › Team › Invite) can join. <Link href="/docs/apps">Connecting the apps</Link> has the
        details.
      </p>

      <h2>If something goes wrong</h2>
      <ul>
        <li>
          <b>The apps cannot connect:</b> open <code>http://&lt;address&gt;:3210/version</code> in a browser on the same device. No answer
          means a firewall or the wrong address: check <code>PUBLIC_URL</code> in <code>.env</code>.
        </li>
        <li>
          <b>Labels or fonts do not download:</b> <code>PUBLIC_URL</code> and <code>PUBLIC_SITE_URL</code> must be addresses your devices
          can reach, not <code>127.0.0.1</code>.
        </li>
        <li>
          <b>The deploy step failed:</b> <code>docker compose logs deploy</code> shows why; run <code>docker compose up -d</code> again
          once fixed.
        </li>
      </ul>
    </>
  );
}
