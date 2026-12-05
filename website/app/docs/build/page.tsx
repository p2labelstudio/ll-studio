import type { Metadata } from "next";
import Code from "@/components/Code";
import { REPO } from "@/lib/site";

export const metadata: Metadata = {
  title: "Build from source",
  description: "Build LL Studio from source: the desktop app for Windows and Linux, the Android app, the server image and the website.",
};

export default function Build() {
  return (
    <>
      <h1>Build from source</h1>
      <p className="docs-lead">
        Everything in the community edition builds from the <a href={REPO}>repository</a>: the desktop app (Rust), the Android app
        (Kotlin with a Rust engine), the server (TypeScript on Convex) and this website (Next.js).
      </p>
      <Code label="Get the source">{`git clone ${REPO}
cd ll-studio`}</Code>

      <h2>Desktop app</h2>
      <p>
        Needs <a href="https://rustup.rs">Rust</a> (stable). The PDF engine (PDFium) is downloaded by the build.
      </p>
      <Code label="Windows: tests, then dist\community\">{`.\\build.ps1`}</Code>
      <Code label="Linux, built in Docker from any system: dist/linux/community/">{`sh tools/linux/build.sh`}</Code>
      <Code label="Run the tests on their own">{`bash tools/fetch-pdfium.sh
cargo test`}</Code>
      <p>
        macOS builds and the iPhone app need a Mac; see <code>.github/workflows/desktop.yml</code>, <code>.github/workflows/ios.yml</code>{" "}
        and <code>mobile/ios/README.md</code>.
      </p>

      <h2>Android app</h2>
      <p>
        Needs JDK 17, the Android SDK and NDK, and <code>cargo-ndk</code>. The build makes APKs for each phone architecture in{" "}
        <code>dist/mobile/community/</code>.
      </p>
      <Code label="Windows">{`.\\mobile\\build.ps1`}</Code>
      <Code label="Linux or macOS">{`cargo install cargo-ndk
sh tools/release/android-ci.sh community`}</Code>
      <p>
        Without a key of your own, Gradle signs with Android&rsquo;s debug key: fine for testing. For a release, sign with your own key
        (see <a href="/docs/publish">Publish your own builds</a>).
      </p>

      <h2>Server image</h2>
      <p>
        The <code>deploy</code> service in <code>server/docker/docker-compose.yml</code> builds from source when you ask:
      </p>
      <Code label="Build and run the server from this source">{`cd server/docker
./setup.sh
docker compose up -d --build`}</Code>
      <Code label="Server tests (with a server running)">{`cd server
npm install
npm test`}</Code>

      <h2>Website</h2>
      <Code label="Run the website locally">{`cd website
npm install
npm run dev`}</Code>
      <p>
        <code>npm run build</code> exports a static site to <code>website/out/</code>; <code>npx wrangler deploy</code> serves it from
        Cloudflare Workers with <code>worker/index.ts</code> (country lookup and the contact form). Its settings are in{" "}
        <code>website/.env.production</code>.
      </p>

      <h2>Where things are</h2>
      <div className="tablewrap" tabIndex={0} role="region" aria-labelledby="layout-caption">
        <table className="compare docs-table">
          <caption id="layout-caption" className="sr-only">
            Repository layout
          </caption>
          <thead>
            <tr>
              <th scope="col">Part</th>
              <th scope="col">Folder</th>
              <th scope="col">Tests</th>
            </tr>
          </thead>
          <tbody>
            <tr>
              <th scope="row">Desktop app</th>
              <td>
                <code>src/</code>
              </td>
              <td>
                <code>cargo test</code>
              </td>
            </tr>
            <tr>
              <th scope="row">Phone engine</th>
              <td>
                <code>mobile/core/</code>
              </td>
              <td>
                <code>cargo test</code> in that folder
              </td>
            </tr>
            <tr>
              <th scope="row">Android app</th>
              <td>
                <code>mobile/android/</code>
              </td>
              <td>
                <code>./gradlew :app:compileCommunityDebugKotlin</code>
              </td>
            </tr>
            <tr>
              <th scope="row">Server</th>
              <td>
                <code>server/</code>
              </td>
              <td>
                <code>npm test</code>
              </td>
            </tr>
            <tr>
              <th scope="row">Website</th>
              <td>
                <code>website/</code>
              </td>
              <td>
                <code>npm run build</code>
              </td>
            </tr>
          </tbody>
        </table>
      </div>
      <p>
        Contributions are welcome, printer support most of all: see <a href={`${REPO}/blob/main/CONTRIBUTING.md`}>CONTRIBUTING.md</a>.
      </p>
    </>
  );
}
