import Link from "next/link";

import { PageHero } from "@/components/page-hero";
import { buttonVariants } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { cn } from "@/lib/utils";

const faqs = [
  {
    q: "What is StorySeed?",
    a: "StorySeed is a drawing engine that lets AI assistants create and export images. It runs as a local MCP server, so your AI can draw shapes, text, and images through natural conversation.",
  },
  {
    q: "What AI clients work with StorySeed?",
    a: "StorySeed works with any MCP-compatible client, including Cursor, Claude Desktop, and others that support the Model Context Protocol.",
  },
  {
    q: "Do I need to know how to code?",
    a: "No. Once installed, you interact with StorySeed through your AI assistant using natural language. Just describe what you want to create.",
  },
  {
    q: "Does StorySeed require an internet connection?",
    a: "StorySeed runs entirely on your local machine. No data is sent to the cloud. The only time an internet connection is needed is for license validation (Pro tier) and initial installation.",
  },
  {
    q: "What's the difference between Free and Pro?",
    a: "Free lets you create up to two compositions per project, save, reopen and export at up to 8K. Pro adds unlimited compositions per project, image asset imports and supersampling. If you return to Free, you can keep editing and exporting existing work.",
  },
  {
    q: "How do I activate a Pro license?",
    a: "Set the OMNIDRAW_LICENSE_KEY environment variable to your license key and restart your MCP client. Visit the install page for step-by-step instructions.",
  },
  {
    q: "What image formats does StorySeed export?",
    a: "Both plans export PNG, JPEG and WebP. Pro supersampling smooths edges while keeping the original image dimensions.",
  },
  {
    q: "Can I use StorySeed for commercial projects?",
    a: "Yes. Images you create with StorySeed are yours. There are no restrictions on how you use the output.",
  },
  {
    q: "What operating systems are supported?",
    a: "StorySeed supports Windows, macOS, and Linux. You need Python 3.10 or later to install the package.",
  },
  {
    q: "Where can I get help or report issues?",
    a: "You can reach us through GitHub Issues or our community channels. We actively respond to bug reports and feature requests.",
  },
];

export default function FaqPage() {
  return (
    <main className="bg-zinc-50">
      <PageHero
        eyebrow="FAQ"
        title="Frequently asked questions"
        description="Quick answers about installing, using, and getting the most out of StorySeed."
      />

      <section className="mx-auto max-w-4xl space-y-4 px-6 py-20 lg:px-10">
        {faqs.map((faq) => (
          <Card key={faq.q}>
            <CardHeader>
              <CardTitle className="text-lg">{faq.q}</CardTitle>
            </CardHeader>
            <CardContent>
              <p className="text-sm leading-7 text-zinc-600">{faq.a}</p>
            </CardContent>
          </Card>
        ))}
      </section>

      <section className="mx-auto max-w-4xl px-6 pb-20 lg:px-10">
        <Card className="border-zinc-200 bg-white">
          <CardContent className="flex flex-col items-center gap-4 pt-8 pb-8 text-center">
            <h3 className="text-xl font-semibold">Still have questions?</h3>
            <p className="text-sm text-zinc-600">
              Check out the installation guide or see examples of what StorySeed can do.
            </p>
            <div className="flex flex-wrap gap-3">
              <Link href="/docs/install" className={cn(buttonVariants())}>
                Installation guide
              </Link>
              <Link href="/examples" className={cn(buttonVariants({ variant: "outline" }))}>
                See examples
              </Link>
            </div>
          </CardContent>
        </Card>
      </section>
    </main>
  );
}
