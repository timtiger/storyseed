import type { ReactNode } from "react";

import { Badge } from "@/components/ui/badge";

type PageHeroProps = {
  eyebrow?: string;
  title: string;
  description: string;
  children?: ReactNode;
  artwork?: ReactNode;
};

export function PageHero({
  eyebrow,
  title,
  description,
  children,
  artwork,
}: PageHeroProps) {
  return (
    <section className={artwork ? "bg-zinc-50" : "bg-white"}>
      <div className={artwork
        ? "mx-auto grid max-w-6xl items-center gap-4 px-5 py-10 text-center md:grid-cols-[1.2fr_1fr] md:gap-6 md:px-6 md:py-16 md:text-left lg:px-10 lg:py-20"
        : "mx-auto max-w-6xl px-6 py-16 lg:px-10"}>
        <div className="max-w-3xl space-y-5">
          {eyebrow && artwork ? (
            <p className="text-sm font-semibold text-action">{eyebrow}</p>
          ) : eyebrow ? (
            <Badge variant="secondary" className="w-fit">
              {eyebrow}
            </Badge>
          ) : null}
          <h1 className={artwork
            ? "text-balance text-[clamp(2.25rem,5vw,4.5rem)] font-semibold leading-[1.04] tracking-[-0.045em] text-zinc-900"
            : "text-4xl font-semibold tracking-tight text-zinc-900 sm:text-5xl"}>
            {title}
          </h1>
          <p className="text-pretty text-lg leading-8 text-zinc-600">{description}</p>
          {children}
        </div>
        {artwork}
      </div>
    </section>
  );
}
