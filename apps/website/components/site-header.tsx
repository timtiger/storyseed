import Image from "next/image";
import Link from "next/link";

import { cn } from "@/lib/utils";

const navItems = [
  { href: "/", label: "Home" },
  { href: "/pricing", label: "Free & open source" },
  { href: "/docs/install", label: "Install" },
  { href: "/examples", label: "Examples" },
  { href: "/faq", label: "FAQ" },
];

export function SiteHeader() {
  return (
    <header className="bg-white/80 backdrop-blur-xl">
      <div className="mx-auto flex max-w-6xl items-center justify-between px-6 py-3 lg:px-10">
        <Link href="/" className="inline-flex items-center gap-2 text-lg font-semibold tracking-tight text-zinc-950">
          <Image src="/chameleon.png" alt="" width={36} height={36} loading="eager" />
          StorySeed
        </Link>
        <nav className="hidden items-center gap-6 md:flex">
          {navItems.map((item) => (
            <Link
              key={item.href}
              href={item.href}
              className={cn(
                "text-sm font-medium text-zinc-600 transition-colors hover:text-zinc-950",
              )}
            >
              {item.label}
            </Link>
          ))}
        </nav>
      </div>
    </header>
  );
}
