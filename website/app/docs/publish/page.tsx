import type { Metadata } from "next";
import Code from "@/components/Code";
import { REPO } from "@/lib/site";

export const metadata: Metadata = {
  title: "Publish your own builds",
  description: "Ship your own LL Studio builds from a fork: GitHub Actions releases, signed updates, Android signing and your own server image.",
};

export default function Publish() {
  return (
    <>
      <h1>Publish your own builds</h1>
      <p className="docs-lead">
        A fork can ship its own apps with the same pipeline LL Studio uses: a version tag builds Windows, Linux and Android on GitHub
        Actions, makes a GitHub release with the notes, and publishes signed updates the apps install themselves.
      </p>

      <h2>How a release works</h2>
      <ol>
        <li>
          Write what changed under <code>## Unreleased</code> in <code>CHANGELOG.md</code>: the first line is the summary the apps show,
          then a list.
        </li>
        <li>
          Run <code>node tools/release/release.mjs 1.2.3</code>. It sets the version everywhere, dates the changelog section, commits, tags{" "}
          <code>v1.2.3</code> and pushes.
        </li>
        <li>
          The tag starts <code>.github/workflows/release.yml</code>: tests and builds for each platform, the GitHub release, the update
          files, and the server image <code>:1.2.3</code> and <code>:latest</code>.
        </li>
      </ol>
      <p>
        Between releases, pushes only run the checks for what they touched (desktop, Android, server or website), and a push that changes
        the website deploys it.
      </p>

      <h2>Make it yours</h2>
      <p>
        The community apps look for updates at the address in <code>tools/release/community.env</code> and only install updates signed
        with its key. A fork either empties both lines (no updates) or uses its own:
      </p>
      <Code label="Make your own update signing key">{`openssl genpkey -algorithm ed25519 -out update-ed25519.pem
openssl pkey -in update-ed25519.pem -pubout -outform DER | tail -c 32 | base64`}</Code>
      <p>
        Put the printed public key in <code>LL_UPDATE_KEY</code> and your download address in <code>LL_UPDATE_URL</code>. Keep the{" "}
        <code>.pem</code> file safe and private: lose it and installed apps can no longer update; leak it and someone else can.
      </p>
      <p>
        <code>tools/release/publish.mjs</code> uploads the builds and the signed <code>latest.json</code> to a Cloudflare R2 bucket. To host
        them elsewhere, upload the same files (it shows them with <code>--dry-run</code>) to any static host.
      </p>

      <h2>Repository secrets</h2>
      <p>
        In your fork: Settings › Environments › New environment, name it <code>release</code>, and add:
      </p>
      <div className="tablewrap" tabIndex={0} role="region" aria-labelledby="secrets-caption">
        <table className="compare docs-table">
          <caption id="secrets-caption" className="sr-only">
            Release secrets
          </caption>
          <thead>
            <tr>
              <th scope="col">Secret</th>
              <th scope="col">What it is</th>
            </tr>
          </thead>
          <tbody>
            <tr>
              <th scope="row">
                <code>LL_UPDATE_SIGNING_KEY</code>
              </th>
              <td>The contents of your update-ed25519.pem.</td>
            </tr>
            <tr>
              <th scope="row">
                <code>ANDROID_KEYSTORE_BASE64</code>
              </th>
              <td>
                Your Android signing keystore, base64 (<code>base64 -w0 release.jks</code>), with <code>ANDROID_STORE_PASSWORD</code>,{" "}
                <code>ANDROID_KEY_ALIAS</code> and <code>ANDROID_KEY_PASSWORD</code>.
              </td>
            </tr>
            <tr>
              <th scope="row">
                <code>CLOUDFLARE_API_TOKEN</code>
              </th>
              <td>
                Only when publishing to Cloudflare (R2 for updates, Workers for the website); also change the account id in the workflows
                and <code>wrangler.jsonc</code>.
              </td>
            </tr>
          </tbody>
        </table>
      </div>
      <p>
        Make an Android keystore once with{" "}
        <code>keytool -genkeypair -v -keystore release.jks -keyalg RSA -keysize 4096 -validity 10000 -alias release</code>, and keep it:
        Android only installs updates signed with the same key.
      </p>

      <h2>Your own server image</h2>
      <p>
        <code>.github/workflows/server-image.yml</code> publishes the server image to your fork&rsquo;s GitHub packages. Change the image name
        in it and in <code>server/docker/docker-compose.yml</code> to <code>ghcr.io/&lt;you&gt;/ll-studio-server</code>.
      </p>

      <h2>The licence</h2>
      <p>
        LL Studio is AGPL-3.0: if you distribute your builds or run a modified server for others, share your source under the same licence.
        The name &ldquo;LL Studio&rdquo; and the logo are trademarks: give your edition its own name and icon (see{" "}
        <a href={`${REPO}/blob/main/TRADEMARKS.md`}>TRADEMARKS.md</a>).
      </p>
    </>
  );
}
