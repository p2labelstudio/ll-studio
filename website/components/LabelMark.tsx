/** The page's one motif: a die-cut label (rounded corners, a notch on each short edge). */
export function LabelMark({
  className,
  title,
}: {
  className?: string;
  title?: string;
}) {
  return (
    <svg
      className={className}
      viewBox="0 0 24 18"
      role={title ? "img" : undefined}
      aria-label={title}
      aria-hidden={title ? undefined : true}
      focusable="false"
    >
      <path
        fill="currentColor"
        d="M3 0H21Q24 0 24 3V7A2 2 0 0 0 24 11V15Q24 18 21 18H3Q0 18 0 15V11A2 2 0 0 0 0 7V3Q0 0 3 0Z"
      />
    </svg>
  );
}

/** The LL Studio logo: the die-cut label with "LL" knocked out of it (app/icon.svg is the same shape). */
export function BrandMark({ className }: { className?: string }) {
  return (
    <svg className={className} viewBox="6 13 52 38" aria-hidden="true" focusable="false">
      <path
        fill="currentColor"
        fillRule="evenodd"
        d="M13 13H51A7 7 0 0 1 58 20V27A5 5 0 0 0 58 37V44A7 7 0 0 1 51 51H13A7 7 0 0 1 6 44V37A5 5 0 0 0 6 27V20A7 7 0 0 1 13 13ZM16 19V43H30V36H23V19ZM35 27V43H49V36H42V27Z"
      />
    </svg>
  );
}
