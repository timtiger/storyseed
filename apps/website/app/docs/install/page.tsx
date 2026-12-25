import Link from "next/link";

import { PageHero } from "@/components/page-hero";
import { buttonVariants } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { cn } from "@/lib/utils";

export default function InstallPage() {
  return (
    <main className="bg-zinc-50">
      <PageHero
        eyebrow="Install"
        title="Get StorySeed running in minutes"
        description="Install StorySeed with one command, add it to your MCP client, and start creating images with AI right away."
      />

      <section className="mx-auto grid max-w-6xl gap-6 px-6 py-20 lg:grid-cols-2 lg:px-10">
        <Card>
          <CardHeader>
            <CardTitle>Step 1 — Install StorySeed</CardTitle>
          </CardHeader>
          <CardContent className="space-y-4">
            <p className="text-sm leading-7 text-zinc-600">
              StorySeed still uses the Python package name <code>omnidraw</code>. Make sure you have Python 3.10+
              installed, then run:
            </p>
            <pre className="overflow-x-auto rounded-lg bg-zinc-950 p-4 text-sm leading-7 text-zinc-200">
              <code>pip install omnidraw</code>
            </pre>
            <p className="text-sm leading-7 text-zinc-600">
              This installs the <code className="rounded bg-zinc-100 px-1.5 py-0.5 text-zinc-800">omnidraw</code> command
              on your system.
            </p>
          </CardContent>
        </Card>

        <Card>
          <CardHeader>
            <CardTitle>Step 2 — Add to your MCP client</CardTitle>
          </CardHeader>
          <CardContent className="space-y-4">
            <p className="text-sm leading-7 text-zinc-600">
              Add the following entry to your MCP client&apos;s server configuration
              (e.g. Cursor, Claude Desktop, or any MCP-compatible client):
            </p>
            <pre className="overflow-x-auto rounded-lg bg-zinc-950 p-4 text-sm leading-7 text-zinc-200">
              <code>{`{
  "mcpServers": {
    "omnidraw": {
      "command": "omnidraw"
    }
  }
}`}</code>
            </pre>
            <p className="text-sm leading-7 text-zinc-600">
              Reload or restart your MCP client. StorySeed will appear as an available
              tool your AI can call.
            </p>
          </CardContent>
        </Card>
      </section>

      <section className="mx-auto max-w-6xl px-6 pb-20 lg:px-10">
        <Card className="border-zinc-200 bg-white">
          <CardHeader>
            <CardTitle>Step 3 — Start drawing</CardTitle>
          </CardHeader>
          <CardContent className="space-y-4">
            <p className="text-sm leading-7 text-zinc-600">
              Once connected, just tell your AI what you want to draw. StorySeed provides
              tools for your AI to:
            </p>
            <ul className="grid gap-2 text-sm text-zinc-600 sm:grid-cols-2">
              {[
                "Create and manage projects",
                "Add compositions with custom sizes",
                "Draw shapes, text, and images",
                "Inspect canvas state",
                "Undo / redo changes",
                "Export images as PNG",
              ].map((item) => (
                <li key={item} className="flex items-start gap-2">
                  <span className="mt-1.5 size-1.5 shrink-0 rounded-full bg-zinc-400" />
                  {item}
                </li>
              ))}
            </ul>
          </CardContent>
        </Card>
      </section>

      <section className="mx-auto max-w-6xl px-6 pb-20 lg:px-10">
        <h3 className="text-xl font-semibold mb-6">System requirements</h3>
        <div className="grid gap-6 sm:grid-cols-3">
          {[
            { title: "Python", detail: "3.10 or later" },
            { title: "OS", detail: "Windows, macOS, or Linux" },
            { title: "MCP client", detail: "Any MCP-compatible AI client" },
          ].map((req) => (
            <Card key={req.title} className="border-zinc-200">
              <CardContent className="pt-6">
                <p className="font-medium text-zinc-900">{req.title}</p>
                <p className="mt-1 text-sm text-zinc-600">{req.detail}</p>
              </CardContent>
            </Card>
          ))}
        </div>
      </section>

      <section className="mx-auto max-w-6xl px-6 pb-20 lg:px-10">
        <Card className="border-zinc-900 bg-zinc-900 text-white">
          <CardHeader>
            <CardTitle className="text-white">Pro license activation</CardTitle>
          </CardHeader>
          <CardContent className="space-y-4 text-sm leading-7 text-zinc-300">
            <p>
              Set your license key as an environment variable to unlock unlimited
              compositions per project, asset imports and supersampling.
            </p>
            <pre className="overflow-x-auto rounded-lg bg-zinc-950 p-4 text-zinc-200">
              <code>{`# Set your Pro license key
export OMNIDRAW_LICENSE_KEY="your-license-key"

# Then restart your MCP client`}</code>
            </pre>
            <p>
              Don&apos;t have a license key yet?{" "}
              <Link href="/pricing" className="text-white underline underline-offset-4 hover:text-zinc-100">
                View pricing plans
              </Link>
            </p>
          </CardContent>
        </Card>
      </section>

      <section className="mx-auto max-w-6xl px-6 pb-20 lg:px-10">
        <div className="flex flex-wrap gap-3">
          <Link href="/examples" className={cn(buttonVariants())}>
            See examples
          </Link>
          <Link href="/faq" className={cn(buttonVariants({ variant: "outline" }))}>
            FAQ
          </Link>
        </div>
      </section>
    </main>
  );
}
