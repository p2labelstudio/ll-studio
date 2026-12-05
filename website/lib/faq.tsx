import Link from "next/link";
import type { Faq } from "@/components/FaqCards";

export const homeFaq: Faq[] = [
  {
    tab: "Offline",
    q: "Does it work without internet?",
    a: "Designing and printing to a printer on the same device works offline. Cloud sync and printing through another device need internet on both devices. Anything you change offline is sent when you reconnect.",
  },
  {
    tab: "Printers",
    q: "Which printers does it support?",
    a: (
      <>
        Any printer with a Windows driver, plus Dothantech and WePrint, TSPL, ZPL and ESC/POS printers directly.{" "}
        <Link href="/printers" className="link">
          See the full list
        </Link>
        , including what is still on the way.
      </>
    ),
  },
  {
    tab: "Counting",
    q: "What counts as a printer, and who is an editor?",
    a: "A printer is counted once, whichever device it is connected through. An editor is anyone who designs or changes templates. People who only print are free and unlimited on Team and above.",
  },
  {
    tab: "Trial",
    q: "What happens when the 14-day trial ends?",
    a: "You keep everything. The account drops to Free: anything beyond its limits is locked and read-only, never deleted. Pick a plan any time and it unlocks again.",
  },
  {
    tab: "Platforms",
    q: "Which platforms does it run on?",
    a: "Today: Windows 10 and 11 (64-bit), Linux (64-bit) and Android 8.0 and newer. macOS and iOS are coming soon. The phone app speaks English and eleven Indian languages.",
  },
  {
    tab: "Security",
    q: "Are my labels and data private?",
    a: (
      <>
        Each account only sees its own documents, devices and jobs, over HTTPS. Data is not end-to-end encrypted yet; the{" "}
        <Link href="/security" className="link">
          security page
        </Link>{" "}
        says exactly what is and is not protected.
      </>
    ),
  },
];

export const pricingFaq: Faq[] = [
  {
    tab: "Trial",
    q: "Why does the trial give me Business, not Free?",
    a: "So you can try the roles, history and extra printers before deciding. After 14 days, you pick a plan or you fall back to Free. No card is needed to start.",
  },
  {
    tab: "Printers",
    q: "Can I add printers without changing plan?",
    a: "On Team and Business, yes: extra printers are $4 and $3 a month each. On Solo and Free the limit is fixed, and the next plan up is the way to grow.",
  },
  {
    tab: "Editors",
    q: "Why are only editors limited, not users?",
    a: "Staff who press Print cost us almost nothing, and the more of your team uses LL Studio, the better it works. So printing is free for everyone on Team and above.",
  },
  {
    tab: "Replacing",
    q: "Replacing a printer?",
    a: "Remove the old one from your plan in Your plan > Usage and the new one takes its place. A printer counts once it prints and stops counting after 30 days unused. A removed printer can't print on that plan again for 30 days, and you can remove at most 3 printers per 30 days.",
  },
  {
    tab: "Devices",
    q: "Is there a device limit?",
    a: "Not in practice. Devices are fair use on Team and above. We only look into it when one account shows dozens of phones on a small plan.",
  },
  {
    tab: "Billing",
    q: "Yearly or monthly?",
    a: "Yearly costs the equivalent of ten months. Monthly is available on every paid plan. Prices are in US dollars, and local pricing is on the way.",
  },
  {
    tab: "Enterprise",
    q: "What does Enterprise add?",
    a: "Unlimited printers and editors, single sign-on, API access, custom retention and a service-level agreement. Pricing depends on your size, from about $250 a month.",
  },
];
