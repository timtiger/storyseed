import Link from "next/link";
import { ArrowRight, Check } from "lucide-react";

import { PageHero } from "@/components/page-hero";
import { Badge } from "@/components/ui/badge";
import { buttonVariants } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { cn } from "@/lib/utils";

const CREEM_CHECKOUT_URL = process.env.NEXT_PUBLIC_CREEM_CHECKOUT_URL || "#";

const freeFeatures = [
  "Unlimited drawing commands",
  "Create and manage compositions",
  "Draw, inspect, undo, redo",
  "Export images (PNG)",
  "Up to 2 compositions",
];

const proFeatures = [
  "Everything in Free",
  "Unlimited compositions",
  "Import and reuse image assets",
  "Save and reopen projects",
  "Advanced export with supersampling",
  "Priority support",
];

export default function PricingPage() {
  return (
    <main className="bg-zinc-50">
      <PageHero
        eyebrow="Pricing"
        title="Start free, upgrade when you need more"
        description="OmniDraw is free for everyday use. Upgrade to Pro to unlock the full project workflow, reusable assets, and high-resolution exports."
      />

      <section className="mx-auto max-w-6xl px-6 py-20 lg:px-10">
        <div className="grid gap-6 lg:grid-cols-2">
          <Card className="border-zinc-200">
            <CardHeader>
              <Badge variant="secondary" className="w-fit">
                Free
              </Badge>
              <CardTitle className="text-2xl">$0 / month</CardTitle>
              <CardDescription>
                Perfect for trying out AI-powered drawing and creating quick compositions.
              </CardDescription>
            </CardHeader>
            <CardContent className="space-y-3">
              {freeFeatures.map((item) => (
                <div key={item} className="flex items-start gap-3 text-sm text-zinc-700">
                  <Check className="mt-0.5 size-4 text-zinc-900" />
                  <span>{item}</span>
                </div>
              ))}
              <div className="pt-4">
                <Link href="/docs/install" className={cn(buttonVariants())}>
                  Install free
                </Link>
              </div>
            </CardContent>
          </Card>

          <Card className="border-zinc-900 bg-zinc-900 text-white">
            <CardHeader>
              <Badge variant="outline" className="w-fit border-zinc-700 text-zinc-300">
                Pro
              </Badge>
              <CardTitle className="text-2xl text-white">$12 / month</CardTitle>
              <CardDescription className="text-zinc-400">
                For power users who need the complete creative workflow with reusable
                assets and high-quality output.
              </CardDescription>
            </CardHeader>
            <CardContent className="space-y-3">
              {proFeatures.map((item) => (
                <div key={item} className="flex items-start gap-3 text-sm text-zinc-300">
                  <Check className="mt-0.5 size-4 text-white" />
                  <span>{item}</span>
                </div>
              ))}
              <div className="pt-4">
                <a
                  href={CREEM_CHECKOUT_URL}
                  target="_blank"
                  rel="noopener noreferrer"
                  className={cn(
                    buttonVariants({ size: "lg" }),
                    "bg-white text-zinc-900 hover:bg-zinc-100",
                  )}
                >
                  Buy Pro
                  <ArrowRight className="size-4" />
                </a>
              </div>
            </CardContent>
          </Card>
        </div>

        <div className="mt-16 mx-auto max-w-3xl">
          <h3 className="text-xl font-semibold text-center mb-8">Feature comparison</h3>
          <div className="overflow-hidden rounded-xl border border-zinc-200 bg-white">
            <table className="w-full text-sm">
              <thead>
                <tr className="border-b border-zinc-200 bg-zinc-50">
                  <th className="px-5 py-3.5 text-left font-medium text-zinc-700">Feature</th>
                  <th className="px-5 py-3.5 text-center font-medium text-zinc-700">Free</th>
                  <th className="px-5 py-3.5 text-center font-medium text-zinc-700">Pro</th>
                </tr>
              </thead>
              <tbody>
                {[
                  ["Drawing commands", "Unlimited", "Unlimited"],
                  ["Compositions", "Up to 2", "Unlimited"],
                  ["Image export (PNG)", "Yes", "Yes"],
                  ["Supersampling export", "—", "Yes"],
                  ["Import image assets", "—", "Yes"],
                  ["Save / open projects", "—", "Yes"],
                  ["Priority support", "—", "Yes"],
                ].map(([feature, free, pro]) => (
                  <tr key={feature} className="border-b border-zinc-100 last:border-0">
                    <td className="px-5 py-3 text-zinc-700">{feature}</td>
                    <td className="px-5 py-3 text-center text-zinc-600">{free}</td>
                    <td className="px-5 py-3 text-center text-zinc-900 font-medium">{pro}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </div>

        <section className="mt-16 rounded-xl border border-zinc-200 bg-white p-8">
          <h3 className="text-xl font-semibold mb-4">How purchasing works</h3>
          <div className="grid gap-6 md:grid-cols-3">
            <div className="space-y-2">
              <div className="flex size-8 items-center justify-center rounded-full bg-zinc-900 text-sm font-semibold text-white">
                1
              </div>
              <p className="font-medium text-zinc-900">Buy Pro</p>
              <p className="text-sm leading-7 text-zinc-600">
                Click &ldquo;Buy Pro&rdquo; above. You&apos;ll be taken to a secure
                checkout page powered by Creem.
              </p>
            </div>
            <div className="space-y-2">
              <div className="flex size-8 items-center justify-center rounded-full bg-zinc-900 text-sm font-semibold text-white">
                2
              </div>
              <p className="font-medium text-zinc-900">Get your license key</p>
              <p className="text-sm leading-7 text-zinc-600">
                After payment, you&apos;ll receive a license key via email and on the
                confirmation page. Copy it.
              </p>
            </div>
            <div className="space-y-2">
              <div className="flex size-8 items-center justify-center rounded-full bg-zinc-900 text-sm font-semibold text-white">
                3
              </div>
              <p className="font-medium text-zinc-900">Activate</p>
              <p className="text-sm leading-7 text-zinc-600">
                Set <code className="rounded bg-zinc-100 px-1.5 py-0.5 text-xs text-zinc-800">OMNIDRAW_LICENSE_KEY</code> in
                your MCP config and reload. Pro features unlock instantly.
              </p>
            </div>
          </div>
        </section>

        <div className="mt-10 flex flex-wrap gap-3">
          <Link href="/docs/install" className={cn(buttonVariants())}>
            Installation guide
          </Link>
          <Link href="/faq" className={cn(buttonVariants({ variant: "outline" }))}>
            See FAQ
          </Link>
        </div>
      </section>
    </main>
  );
}
