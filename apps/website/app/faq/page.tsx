import Link from "next/link";

import { PageHero } from "@/components/page-hero";
import { buttonVariants } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { cn } from "@/lib/utils";

const faqs = [
  {
    q: "What is OmniDraw?",
    a: "OmniDraw is a drawing engine that lets AI assistants create and export images. It runs as a local MCP server, so your AI can draw shapes, text, and images through natural conversation.",
  },
  {
    q: "What AI clients work with OmniDraw?",
    a: "OmniDraw works with any MCP-compatible client, including Cursor, Claude Desktop, and others that support the Model Context Protocol.",
  },
  {
    q: "Do I need to know how to code?",
    a: "No. Once installed, you interact with OmniDraw through your AI assistant using natural language. Just describe what you want to create.",
  },
  {
    q: "Does OmniDraw require an internet connection?",
    a: "OmniDraw runs entirely on your local machine. No data is sent to the cloud. The only time an internet connection is needed is for license validation (Pro tier) and initial installation.",
  },
  {
    q: "What's the difference between Free and Pro?",
    a: "Free gives you the full drawing workflow with up to 2 compositions. Pro unlocks unlimited compositions, reusable image assets, project save/open, and high-resolution supersampling exports.",
  },
  {
    q: "How do I activate a Pro license?",
    a: "Set the OMNIDRAW_LICENSE_KEY environment variable to your license key and restart your MCP client. Visit the install page for step-by-step instructions.",
  },
  {
    q: "What image formats does OmniDraw export?",
    a: "OmniDraw currently exports PNG images. Pro users can also use supersampling for higher-resolution output.",
  },
  {
    q: "Can I use OmniDraw for commercial projects?",
    a: "Yes. Images you create with OmniDraw are yours. There are no restrictions on how you use the output.",
  },
  {
    q: "What operating systems are supported?",
    a: "OmniDraw supports Windows, macOS, and Linux. You need Python 3.10 or later to install the package.",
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
        description="Quick answers about installing, using, and getting the most out of OmniDraw."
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
              Check out the installation guide or see examples of what OmniDraw can do.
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
