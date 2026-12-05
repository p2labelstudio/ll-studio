import Link from "next/link";

export default function CtaBand({
  word = "Start",
  href = "/download",
  line = "Download LL Studio and get 14 days of the Business plan. No card needed.",
}: {
  word?: string;
  href?: string;
  line?: string;
}) {
  return (
    <Link href={href} className="cta-band" data-rv data-track="cta_click" data-track-props={JSON.stringify({ label: line, location: "cta_band" })}>
      <span className="cta-line">{line}</span>
      <svg className="cta-arrow" viewBox="0 0 48 48" aria-hidden="true" focusable="false">
        <path d="M12 36 36 12M16 12h20v20" fill="none" stroke="currentColor" strokeWidth="4" strokeLinecap="square" />
      </svg>
      <span className="cta-word">{word}</span>
    </Link>
  );
}
