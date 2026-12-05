/** A real screenshot of LL Studio (demo account, demo data). Files live in /public/shots. */
export default function Shot({
  name,
  alt,
  w = 1600,
  h = 1000,
}: {
  name: string;
  alt: string;
  w?: number;
  h?: number;
}) {
  return (
    // eslint-disable-next-line @next/next/no-img-element
    <img className="shot" src={`/shots/${name}.png`} width={w} height={h} alt={alt} loading="lazy" decoding="async" />
  );
}
