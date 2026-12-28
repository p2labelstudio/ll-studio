import type { Metadata } from "next";
import PageHead from "@/components/PageHead";

export const metadata: Metadata = {
  title: "Privacy",
  description: "What LL Studio collects, why, where it is kept, who helps us run the service, and your rights.",
};

export default function Privacy() {
  return (
    <>
      <PageHead title="Privacy." lead="Effective 18 December 2026. Plain words." color="var(--field-5)" />
      <section className="band">
        <div className="prose">
          <h2>Who we are</h2>
          <p>
            LL Studio is made and run by Suvam Sinha and Akash Paul from Kolkata, India (&ldquo;we&rdquo;). This policy covers LL Studio Cloud (the accounts, sync and
            printing service at p2label.com), the official LL Studio apps and this website. Write to us at{" "}
            <a href="mailto:hello@p2label.com">hello@p2label.com</a> about anything here; that address also reaches our grievance officer.
          </p>
          <p>
            If you use LL Studio without an account, or with a server your organization runs itself (the community edition), your labels and
            data stay on your devices and that server. We never see them.
          </p>

          <h2>What we collect</h2>
          <ul>
            <li>
              <b>Your account:</b> email address, a scrypt hash of your password (never the password), the names of the devices you sign in on,
              when they were last seen, and sign-in attempts. Each computer or phone also sends a number that tells it from others with the same
              name, to count your print stations. It is a one-way hash or a random number, so it says nothing about the device.
            </li>
            <li>
              <b>What you sync:</b> labels, templates, pictures, data files, fonts you add, and printer settings. In a team, your team shares them: every member can use them unless an owner or admin restricts an item.
            </li>
            <li>
              <b>Printing and teams:</b> a print log (what was printed, how many, on which printer, by whom, when) and, on plans that have it, an
              activity log of account and team changes. A print job sent to another of your devices passes through the service; its file is deleted once
              it has printed, and a record of the job stays in the print log.
            </li>
            <li>
              <b>Connections you set up:</b> if you connect a shop (for example Shopify), a spreadsheet, a schedule, the Print API or webhooks, we keep
              those settings and the order or row data needed to print the labels.
            </li>
            <li>
              <b>Billing:</b> your plan, its status and renewal date. Card and bank details go to our payment providers, not to us.
            </li>
            <li>
              <b>Messages:</b> what you write to us, including through the contact form (your name, email address and message).
            </li>
            <li>
              <b>Visits to this website and the account pages:</b> which pages you open, links and buttons you click, how far you scroll, how
              much of our videos you watch, the page you came from, your browser&rsquo;s language, time zone and screen size, and an
              approximate location derived from your IP address. Also how fast pages load and any errors in our pages&rsquo; code (the error
              message and file only). On the account pages (app.p2label.com), when you sign up, sign in, sign out or buy a plan, and, once you
              are signed in, your account&rsquo;s email address, so we can see those visits as yours. We never record what you type into a form
              or a password. See Cookies and tracking below.
            </li>
          </ul>

          <h2>Usage data from the apps</h2>
          <p>
            Starting with LL Studio 0.9.5 on Windows, Linux and Android, our analytics service Lumevo records how the app is used.
            When you are signed in, we use your account email to connect activity across the apps, website and account pages.
            When signed out, the app uses a separate random identifier. We also use session identifiers, the app version, edition
            and platform to understand problems on different devices.
          </p>
          <p>
            We record app opens, account actions, guide steps, label creation and saves, import formats, printer types and label
            counts, sync failures, crashes and update results. We exclude label contents, file names and values, printer addresses,
            passwords and error text. These events replace the daily counts sent by older app versions.
          </p>
          <ul>
            <li>
              <b>Official apps</b> ask once after you sign in, and share nothing unless you agree (from version 0.14; older versions share
              usage until you turn it off). Change your choice in Settings › Privacy on Android or Templates › Account › Privacy and usage
              data on Windows and Linux.
            </li>
            <li>
              <b>Community edition</b> sends no usage data unless you agree, including after upgrading from an older version.
              You can change your choice in the same place.
            </li>
          </ul>
          <p>
            Older versions may still send daily feature counts with a random installation number. Our server adds approximate
            country and city from your connection and may associate this location with your signed-in device.
            The separate feedback form is optional. Include a contact email there if you want a reply.
          </p>

          <h2>What we use it for</h2>
          <ul>
            <li>To run the service you asked for: sign-in, sync, printing through your other devices, teams and integrations.</li>
            <li>To send the emails the service needs: password reset codes and team invitations. No newsletters unless you ask for them.</li>
            <li>To bill your plan and keep the records tax law requires.</li>
            <li>To keep the service secure: stopping password guessing and abuse, and investigating problems.</li>
            <li>To understand which pages help people and improve the website, and which app features to improve next.</li>
          </ul>
          <p>We do not sell your data, show ads, or use your labels or data to train AI models.</p>

          <h2>Who helps us run it</h2>
          <ul>
            <li>
              <b>Cloudflare</b> hosts the service, this website and app downloads. Synced files are kept in Cloudflare R2 in the Asia-Pacific
              region; the account database runs on Cloudflare&rsquo;s network.
            </li>
            <li>
              <b>Convex</b> (servers in Ireland, EU) hosts a small number of business accounts that joined before December 2026.
            </li>
            <li>
              <b>Paddle</b> (payments in US dollars, as the merchant of record) and <b>Razorpay</b> (payments in Indian rupees) take payments.
            </li>
            <li>
              <b>Resend</b> sends the service&rsquo;s emails, including the contact form&rsquo;s.
            </li>
            <li>
              <b>Cloudflare Turnstile</b> checks that the contact form is sent by a person, not a bot.
            </li>
            <li>
              <b>Lumevo</b> (api.lumevo.in), our own analytics service, records visits to this website and the account pages and receives app usage events as described above.
            </li>
            <li>
              <b>Fontshare</b> serves this website&rsquo;s fonts, so your browser asks their servers for them.
            </li>
            <li>
              <b>PostYourStartup</b> and <b>NxGn Tools</b> serve the badges at the foot of each page, so your browser asks their servers for
              those pictures.
            </li>
            <li>
              <b>YouTube</b> (Google) plays the videos on the home page and in the blog, only after you press play, from its privacy-enhanced
              youtube-nocookie.com address.
            </li>
          </ul>
          <p>Each of them handles data only to provide their part of the service. We share data with authorities only when the law requires it.</p>

          <h2>Cookies and tracking</h2>
          <p>
            The account pages use one sign-in cookie. This website stores your currency choice in your browser and uses Cloudflare&rsquo;s view of
            your country to show prices in rupees or dollars. There are no advertising cookies. The apps check dl.p2label.com for new versions,
            which sends no account details.
          </p>
          <p>
            This website and the account pages measure visits with our own analytics (Lumevo). It sets one first-party cookie, <code>ATVISID</code>, holding a random
            visitor number for one year, and keeps a visitor and device number in your browser&rsquo;s local storage and a session number for
            the open tab. The device number is worked out from your browser and screen (a fingerprint), so it can come back after you clear
            your browser. We use this only to count and understand visits, never for advertising, and do not sell it. To opt
            out, block cookies and scripts from p2label.com and api.lumevo.in, or use a content blocker.
          </p>

          <h2>How long we keep it</h2>
          <p>
            Until you delete it or your account. Deleting your account (in the app or on your account page) removes your synced labels, files,
            sessions and devices straight away; what you shared with a team stays with that team, and a team owner&rsquo;s shared items and print log go with the team. Items deleted in the apps can be restored by the team&rsquo;s owner and admins for 30 days, then they are gone. Your team&rsquo;s activity
            log keeps a line saying the account was deleted. Billing records are kept for as long as tax law requires (in India, up to eight
            years). Server logs are kept for at most 30 days. Website analytics are kept for up to two years.
          </p>

          <h2>Security</h2>
          <p>
            Connections are encrypted (HTTPS). Passwords are stored as scrypt hashes and session tokens as SHA-256 hashes. Print jobs sent over your
            local network are encrypted with a key only your account&rsquo;s devices hold. Data is not end-to-end encrypted: the service can read
            what it stores, which it needs in order to print it. See the <a href="/security">security page</a>.
          </p>

          <h2>Your rights</h2>
          <p>
            You can see, correct, export and delete your data. Most of this you can do yourself in the app; for anything else write to{" "}
            <a href="mailto:hello@p2label.com">hello@p2label.com</a> and we answer within 30 days. Depending on where you live (for example under
            India&rsquo;s Digital Personal Data Protection Act or the EU&rsquo;s GDPR) you may also object to or restrict some uses, withdraw
            consent, nominate someone to act for you, and complain to your data protection authority. If your account belongs to a team, its
            owner controls the team&rsquo;s shared data.
          </p>

          <h2>Children</h2>
          <p>LL Studio is a tool for businesses and adults. Do not create an account if you are under 18.</p>

          <h2>Changes</h2>
          <p>
            We will post changes here with a new date, and tell account holders by email or in the app before a change that reduces your rights
            takes effect.
          </p>
        </div>
      </section>
    </>
  );
}
