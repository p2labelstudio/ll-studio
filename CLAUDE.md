# LL Studio: notes for Claude

## Public listings

Where LL Studio is listed. Use these links when the site, README, emails or launch posts need them.

| Site | Link | Status |
|---|---|---|
| G2 | https://www.g2.com/products/ll-studio/reviews | Published |
| Capterra | https://www.capterra.com/p/10307537/LL-Studio/ | Published |
| GetApp | https://www.getapp.com/all-software/a/ll-studio/ | Published |
| Software Advice | https://www.softwareadvice.com/product/814863-LL-Studio/ | Published |
| AlternativeTo | https://alternativeto.net/software/ll-studio/ | Pending review |
| SaaSHub | https://www.saashub.com/ll-studio | Verified 26 December 2026, pending approval (the page is already public); verify again every quarter |
| Product Hunt | https://www.producthunt.com/posts/ll-studio (launch id 1347335) | Launched 17 December 2026 |
| YouTube | https://www.youtube.com/watch?v=-O-mYKZFXUQ (channel https://www.youtube.com/@P2Label-ll-studio) | Published |
| LinkedIn | https://www.linkedin.com/company/p2label/ | Published |
| PostYourStartup | https://postyourstartup.com/startup/ll-studio | Published (badge in the site footer and README) |
| NxGn Tools | https://www.nxgntools.com/tools/ll-studio | Queued, launches 1 January 2029 (#7442); the footer badge turns "Featured on" that day (`NXGN` in website/lib/site.ts) |

- Capterra, GetApp and Software Advice are one Gartner vendor portal; each needs its own description.
- The listing copy and checked facts are in `private/marketing/listings.md`; the YouTube upload sheet is
  `private/marketing/youtube.md`.
- Paid plans are on sale since 8 December 2026 (billing details: private/docs). Listings may now
  show the paid prices from website/lib/plans.ts.
- Do not show review badges or star ratings on the site or README until a listing has real reviews.
- The links live in code too: `website/lib/site.ts` (LISTINGS, REVIEW, TOUR, LAUNCH) feeds the footer,
  the structured data, the download page and the launch-day bar. The apps link to the G2 review form
  (`REVIEW_URL` in `src/app/cloud.rs` and the Android `SettingsScreens.kt`).
- On white backgrounds use `assets/brand/mark-light.svg` or `tile-light.svg`, never the cyan mark alone.
