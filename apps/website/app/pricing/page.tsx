import Link from "next/link";
import { PageHero } from "@/components/page-hero";

export default function PricingPage() {
  return (
    <main>
      <PageHero
        eyebrow="StorySeed"
        title="Free & open source"
        description="Create as many canvases as your device supports, reuse assets and export up to 8K with optional supersampling."
      >
        <Link className="underline" href="/docs/install">Get started</Link>
      </PageHero>
    </main>
  );
}
