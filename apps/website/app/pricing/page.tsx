import Link from "next/link";
import { PageHero } from "@/components/page-hero";

export default function PricingPage() {
  return (
    <main>
      <PageHero
        eyebrow="StorySeed"
        title="Free preview"
        description="Create up to two compositions per project, save your work locally and export images up to 8K. No payment or license key is required for the preview."
      >
        <Link className="underline" href="/docs/install">Get started</Link>
      </PageHero>
    </main>
  );
}
