import PageHead from "@/components/PageHead";
import Link from "next/link";

export default function NotFound() {
  return (
    <PageHead title="That label went missing." lead="The page you wanted is not here." color="var(--field-2)">
      <Link href="/" className="btn">
        Back to the start
      </Link>
    </PageHead>
  );
}
