import ImageAsset from "next/image";
import Link from "next/link";
import { ArrowRight, Brush, Download, Image, Layers3, Puzzle, ShieldCheck } from "lucide-react";

import { PageHero } from "@/components/page-hero";
import { Badge } from "@/components/ui/badge";
import { buttonVariants } from "@/components/ui/button";
import {
  Card,
  CardContent,
  CardDescription,
  CardHeader,
  CardTitle,
} from "@/components/ui/card";
import { cn } from "@/lib/utils";

const featureCards = [
  {
    icon: Brush,
    title: "AI draws, you get images",
    description:
      "Tell your AI assistant what to draw. StorySeed handles shapes, text, colors, and layout — then exports pixel-perfect images.",
  },
  {
    icon: Layers3,
    title: "Organize with projects",
    description:
      "Keep your work structured. One project holds multiple compositions and shared assets so nothing gets lost.",
  },
  {
    icon: Image,
    title: "Reusable assets",
    description:
      "Import images once, reuse them across compositions. No need to re-upload the same logo or photo every time.",
  },
  {
    icon: ShieldCheck,
    title: "Runs 100% locally",
    description:
      "Your data stays on your machine. StorySeed runs as a local server — no cloud uploads, no API keys, no latency.",
  },
];

const highlights = [
  {
    title: "Works with any MCP client",
    body:
      "StorySeed speaks the Model Context Protocol. Use it with Cursor, Claude Desktop, or any MCP-compatible AI client.",
  },
  {
    title: "From idea to export in seconds",
    body:
      "Create a project, describe what you want, and export production-ready images — all within one conversation.",
  },
  {
    title: "Free local projects",
    body:
      "Save, reopen and export your work at up to 8K for free.",
  },
];

export default function Home() {
  return (
    <main className="min-h-screen bg-zinc-50 text-zinc-900">
      <PageHero
        artwork={
          <ImageAsset
            src="/images/examples/example-logo.png"
            alt=""
            width={1024}
            height={1024}
            loading="eager"
            className="mx-auto w-4/5 max-w-72 mix-blend-multiply md:w-full md:max-w-none"
          />
        }
        eyebrow="Free & open source"
        title="The drawing engine built for AI"
        description="StorySeed lets your AI assistant create, edit, and export images — right from the chat. Install it once, and start drawing with natural language."
      >
        <div className="flex flex-wrap justify-center gap-2 pt-2 min-[360px]:gap-3 md:justify-start">
          <Link href="/docs/install" className={cn(buttonVariants({ size: "lg" }), "rounded-full bg-action px-3 hover:bg-blue-700 min-[360px]:px-4 sm:px-6")}>
            Get started
            <Download className="size-4" />
          </Link>
          <Link
            href="/examples"
            className={cn(buttonVariants({ variant: "outline", size: "lg" }), "rounded-full border-action bg-transparent px-3 text-action hover:bg-action hover:text-white min-[360px]:px-4 sm:px-6")}
          >
            See examples
            <ArrowRight className="size-4" />
          </Link>
        </div>
      </PageHero>

      <section className="bg-white">
        <div className="mx-auto flex max-w-6xl flex-col gap-10 px-6 py-16 lg:flex-row lg:items-center lg:justify-between lg:px-10">
          <div className="max-w-3xl space-y-6">
            <div className="space-y-4">
              <Badge variant="outline" className="w-fit">
                <Puzzle className="mr-1.5 size-3.5" />
                One-time setup
              </Badge>
              <h2 className="text-3xl font-semibold tracking-tight text-zinc-950">
                Connect StorySeed to your AI assistant
              </h2>
              <p className="max-w-2xl leading-8 text-zinc-600">
                Install with pip, add one line to your MCP client config, and you&apos;re
                done. StorySeed shows up as a drawing tool your AI can call instantly.
              </p>
            </div>
            <div className="flex flex-wrap gap-3">
              <Link href="/docs/install" className={cn(buttonVariants())}>
                Installation guide
              </Link>
              <Link href="/examples" className={cn(buttonVariants({ variant: "outline" }))}>
                See examples
              </Link>
            </div>
          </div>

          <Card className="min-w-0 w-full max-w-xl rounded-3xl border-0 bg-black text-zinc-50 shadow-none">
            <CardHeader>
              <CardTitle className="text-zinc-50">Quick start</CardTitle>
              <CardDescription className="text-zinc-400">
                Two commands and one config — that&apos;s it.
              </CardDescription>
            </CardHeader>
            <CardContent>
              <pre className="overflow-x-auto rounded-lg bg-zinc-900 p-4 text-sm leading-7 text-zinc-200">
                <code>{`# 1. Replace the path with your preview wheel file
python -m pip install ./path/to/storyseed.whl

# 2. Add to your MCP client config
{
  "mcpServers": {
    "storyseed": {
      "command": "storyseed"
    }
  }
}

# 3. Reload your MCP client — done!`}</code>
              </pre>
            </CardContent>
          </Card>
        </div>
      </section>

      <section className="mx-auto max-w-6xl px-6 py-20 lg:px-10">
        <div className="mb-10 max-w-2xl space-y-3">
          <h2 className="text-3xl font-semibold tracking-tight">Why StorySeed</h2>
          <p className="text-zinc-600">
            Purpose-built for AI-driven image creation. No GUI needed — your AI does the
            drawing while you focus on the idea.
          </p>
        </div>
        <div className="grid gap-6 md:grid-cols-2">
          {featureCards.map((item) => {
            const Icon = item.icon;
            return (
              <Card key={item.title} className="rounded-3xl border-0 shadow-none">
                <CardHeader className="space-y-4">
                  <div className="flex size-12 items-center justify-center rounded-xl bg-zinc-100">
                    <Icon className="size-5 text-zinc-700" />
                  </div>
                  <div className="space-y-2">
                    <CardTitle>{item.title}</CardTitle>
                    <CardDescription className="text-sm leading-7 text-zinc-600">
                      {item.description}
                    </CardDescription>
                  </div>
                </CardHeader>
              </Card>
            );
          })}
        </div>
      </section>

      <section className="bg-white">
        <div className="mx-auto grid max-w-6xl gap-6 px-6 py-20 lg:grid-cols-3 lg:px-10">
          {highlights.map((item) => (
            <Card key={item.title} className="border-0 shadow-none">
              <CardHeader>
                <CardTitle>{item.title}</CardTitle>
              </CardHeader>
              <CardContent>
                <p className="text-sm leading-7 text-zinc-600">{item.body}</p>
              </CardContent>
            </Card>
          ))}
        </div>
      </section>

      <section className="mb-20 bg-black py-16">
        <Card className="mx-auto max-w-6xl border-0 bg-black text-white shadow-none lg:px-4">
          <CardHeader>
            <Badge variant="outline" className="w-fit border-zinc-700 text-zinc-300">
              What&apos;s next
            </Badge>
            <CardTitle className="text-3xl text-white">On the roadmap</CardTitle>
            <CardDescription className="max-w-2xl text-zinc-400">
              StorySeed is actively evolving. Here&apos;s what&apos;s coming soon.
            </CardDescription>
          </CardHeader>
          <CardContent className="grid gap-4 text-sm text-zinc-300 md:grid-cols-2">
            <div className="rounded-lg border border-zinc-800 bg-zinc-950 p-4">
              <p className="font-medium text-white">More drawing primitives</p>
              <p className="mt-2 leading-7">
                Gradients, shadows, curves, clipping masks, and richer text styling for
                more expressive compositions.
              </p>
            </div>
            <div className="rounded-lg border border-zinc-800 bg-zinc-950 p-4">
              <p className="font-medium text-white">Templates and smart layouts</p>
              <p className="mt-2 leading-7">
                Pre-built templates for social media posts, banners, diagrams, and more —
                so your AI can start with a solid foundation.
              </p>
            </div>
          </CardContent>
        </Card>
      </section>

      <section className="mx-auto max-w-6xl px-6 pb-20 lg:px-10">
        <div className="grid gap-4 md:grid-cols-3">
          <Link href="/docs/install" className="rounded-xl border border-zinc-200 bg-white p-5 shadow-sm transition-shadow hover:shadow-md">
            <p className="font-medium text-zinc-950">Install</p>
            <p className="mt-2 text-sm leading-7 text-zinc-600">
              Get StorySeed running in your MCP client.
            </p>
          </Link>
          <Link href="/examples" className="rounded-xl border border-zinc-200 bg-white p-5 shadow-sm transition-shadow hover:shadow-md">
            <p className="font-medium text-zinc-950">Examples</p>
            <p className="mt-2 text-sm leading-7 text-zinc-600">
              See what you can create with StorySeed.
            </p>
          </Link>
          <Link href="/faq" className="rounded-xl border border-zinc-200 bg-white p-5 shadow-sm transition-shadow hover:shadow-md">
            <p className="font-medium text-zinc-950">FAQ</p>
            <p className="mt-2 text-sm leading-7 text-zinc-600">
              Answers to common questions.
            </p>
          </Link>
        </div>
      </section>
    </main>
  );
}
