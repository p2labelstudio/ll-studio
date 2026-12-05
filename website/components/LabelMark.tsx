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
