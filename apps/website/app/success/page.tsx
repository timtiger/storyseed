import Link from "next/link";
import { CheckCircle2, Copy } from "lucide-react";

import { PageHero } from "@/components/page-hero";
import { buttonVariants } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { cn } from "@/lib/utils";

export default function SuccessPage() {
  return (
    <main className="bg-zinc-50">
      <PageHero
        eyebrow="Purchase complete"
        title="Welcome to StorySeed Pro!"
        description="Your payment was successful. Follow the steps below to activate your Pro license."
      />

      <section className="mx-auto max-w-3xl space-y-6 px-6 py-20 lg:px-10">
        <Card className="border-green-200 bg-green-50">
          <CardContent className="flex items-start gap-4 pt-6">
            <CheckCircle2 className="mt-0.5 size-6 text-green-600 shrink-0" />
            <div className="space-y-2">
              <p className="font-medium text-green-900">Payment confirmed</p>
              <p className="text-sm leading-7 text-green-800">
                Your license key has been sent to the email address you used during
                checkout. It&apos;s also shown on your order confirmation page from Creem.
              </p>
            </div>
          </CardContent>
        </Card>

        <Card>
          <CardHeader>
            <CardTitle>Step 1 — Find your license key</CardTitle>
          </CardHeader>
          <CardContent className="space-y-3 text-sm leading-7 text-zinc-600">
            <p>
              Check your email for a message from Creem with your license key. It looks
              like this:
            </p>
            <div className="flex items-center gap-3 rounded-lg bg-zinc-100 px-4 py-3 font-mono text-sm text-zinc-800">
              <Copy className="size-4 text-zinc-400 shrink-0" />
              <span>ABC123-XYZ456-XYZ456-XYZ456</span>
            </div>
            <p className="text-xs text-zinc-500">
              (This is an example format — your actual key will be different)
            </p>
          </CardContent>
        </Card>

        <Card>
          <CardHeader>
            <CardTitle>Step 2 — Add the key to your MCP config</CardTitle>
          </CardHeader>
          <CardContent className="space-y-3">
            <p className="text-sm leading-7 text-zinc-600">
              Add <code className="rounded bg-zinc-100 px-1.5 py-0.5 text-zinc-800">STORYSEED_LICENSE_KEY</code> to
              your MCP client&apos;s server configuration:
            </p>
            <pre className="overflow-x-auto rounded-lg bg-zinc-950 p-4 text-sm leading-7 text-zinc-200">
              <code>{`{
  "mcpServers": {
    "storyseed": {
      "command": "storyseed",
      "env": {
        "STORYSEED_LICENSE_KEY": "YOUR-LICENSE-KEY-HERE"
      }
    }
  }
}`}</code>
            </pre>
            <p className="text-sm leading-7 text-zinc-600">
              Replace <code className="rounded bg-zinc-100 px-1.5 py-0.5 text-zinc-800">YOUR-LICENSE-KEY-HERE</code> with
              the actual key from your email.
            </p>
          </CardContent>
        </Card>

        <Card>
          <CardHeader>
            <CardTitle>Step 3 — Reload and verify</CardTitle>
          </CardHeader>
          <CardContent className="space-y-3 text-sm leading-7 text-zinc-600">
            <p>
              Reload or restart your MCP client. StorySeed will automatically verify
              your license on startup. You can confirm by asking your AI assistant to
              check the project info — it will show your license tier as
              <code className="rounded bg-zinc-100 px-1.5 py-0.5 text-zinc-800 ml-1">pro</code>.
            </p>
            <p>
              All Pro features are now unlocked: unlimited compositions, asset import,
              project save/open, and supersampling exports.
            </p>
          </CardContent>
        </Card>

        <div className="flex flex-wrap gap-3 pt-4">
          <Link href="/docs/install" className={cn(buttonVariants())}>
            Full installation guide
          </Link>
          <Link href="/examples" className={cn(buttonVariants({ variant: "outline" }))}>
            See examples
          </Link>
        </div>
      </section>
    </main>
  );
}
