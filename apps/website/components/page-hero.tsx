import type { ReactNode } from "react";

import { Badge } from "@/components/ui/badge";

type PageHeroProps = {
  eyebrow?: string;
  title: string;
  description: string;
  children?: ReactNode;
};

export function PageHero({
  eyebrow,
  title,
  description,
  children,
}: PageHeroProps) {
  return (
    <section className="border-b border-zinc-200 bg-white">
      <div className="mx-auto max-w-6xl px-6 py-16 lg:px-10">
        <div className="max-w-3xl space-y-5">
          {eyebrow ? (
            <Badge variant="secondary" className="w-fit">
              {eyebrow}
            </Badge>
          ) : null}
          <h1 className="text-4xl font-semibold tracking-tight text-zinc-950 sm:text-5xl">
            {title}
          </h1>
          <p className="text-lg leading-8 text-zinc-600">{description}</p>
          {children}
        </div>
      </div>
    </section>
  );
}
