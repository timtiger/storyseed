import Image from "next/image";
import Link from "next/link";

const links = [
  { href: "/pricing", label: "Free & open source" },
  { href: "/docs/install", label: "Install" },
  { href: "/examples", label: "Examples" },
  { href: "/faq", label: "FAQ" },
  { href: "/privacy", label: "Privacy Policy" },
  { href: "/terms", label: "Terms of Service" },
];

export function SiteFooter() {
  return (
    <footer className="border-t border-zinc-200 bg-white">
      <div className="mx-auto flex max-w-6xl flex-col gap-4 px-6 py-10 text-sm text-zinc-500 lg:flex-row lg:items-center lg:justify-between lg:px-10">
        <div>
          <p className="flex items-center gap-1.5 font-medium text-zinc-900">
            <Image src="/chameleon.png" alt="" width={26} height={26} />
            StorySeed
          </p>
          <p className="mt-1">MCP-native drawing engine for AI agents.</p>
        </div>
        <div className="flex flex-wrap gap-4">
          {links.map((link) => (
            <Link key={link.href} href={link.href} className="hover:text-zinc-900">
              {link.label}
            </Link>
          ))}
        </div>
      </div>
    </footer>
  );
}
