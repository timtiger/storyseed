import Image from "next/image";
import { PageHero } from "@/components/page-hero";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";

const examples = [
  {
    title: "Create a social media banner",
    description:
      "Ask your AI to create a project, set up a 1200×630 composition, draw a gradient background, add your brand name in bold text, and export as PNG.",
    prompt: "Create a banner for my blog post about AI tools. Use a dark blue gradient background with white text saying 'The Future of AI Tools' in the center.",
    image: "/images/examples/example-banner.png",
  },
  {
    title: "Design a simple logo",
    description:
      "Start a project, draw shapes and text to compose a logo, iterate with undo/redo until it looks right, then export at high resolution.",
    prompt: "Design a minimal logo for a coffee shop called 'Morning Brew'. Use a circle with a coffee cup icon and the name below it.",
    image: "/images/examples/example-logo.png",
  },
  {
    title: "Build a diagram",
    description:
      "Create a composition, draw rectangles and connecting lines to lay out a flowchart or architecture diagram, add labels, and export.",
    prompt: "Draw a flowchart showing: User Input → Validation → Processing → Database → Response. Use rounded rectangles and arrows.",
    image: "/images/examples/example-diagram.png",
  },
  {
    title: "Generate placeholder images",
    description:
      "Quickly generate colored rectangles with text overlays for wireframes and mockups — great for rapid prototyping.",
    prompt: "Create three 400×300 placeholder images labeled 'Hero', 'Feature 1', and 'Feature 2' with different background colors.",
    image: "/images/examples/example-placeholders.png",
  },
  {
    title: "Use reusable assets (Pro)",
    description:
      "Import a logo or photo once as an asset. Then reference it across multiple compositions — no re-uploading needed.",
    prompt: "Import our company logo, then create two compositions: a business card layout and a letterhead, both using the logo asset.",
    image: "/images/examples/example-assets.png",
  },
  {
    title: "Batch export compositions",
    description:
      "Set up multiple compositions in a single project and export them all. Perfect for generating a set of related visuals.",
    prompt: "Create a project with 4 compositions for social media sizes: Instagram post (1080×1080), Twitter header (1500×500), Facebook cover (820×312), and LinkedIn banner (1584×396).",
    image: "/images/examples/example-batch.png",
  },
];

export default function ExamplesPage() {
  return (
    <main className="bg-zinc-50">
      <PageHero
        eyebrow="Examples"
        title="What you can create with StorySeed"
        description="Here are some common workflows to show what's possible. Just describe what you want to your AI — StorySeed handles the rest."
      />

      <section className="mx-auto max-w-6xl px-6 py-20 lg:px-10">
        <div className="grid gap-8 md:grid-cols-2">
          {examples.map((example) => (
            <Card key={example.title} className="overflow-hidden">
              <div className="relative aspect-[1200/630] w-full">
                <Image
                  src={example.image}
                  alt={example.title}
                  fill
                  className="object-cover"
                />
              </div>
              <CardHeader>
                <CardTitle className="text-lg">{example.title}</CardTitle>
                <CardDescription className="text-sm leading-7 text-zinc-600">
                  {example.description}
                </CardDescription>
              </CardHeader>
              <CardContent>
                <div className="rounded-lg border border-zinc-200 bg-zinc-50 p-4">
                  <p className="mb-2 text-xs font-medium uppercase tracking-wider text-zinc-400">
                    Example prompt
                  </p>
                  <p className="text-sm italic leading-6 text-zinc-700">
                    &ldquo;{example.prompt}&rdquo;
                  </p>
                </div>
              </CardContent>
            </Card>
          ))}
        </div>
      </section>
    </main>
  );
}
