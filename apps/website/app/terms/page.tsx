import { PageHero } from "@/components/page-hero";

export default function TermsPage() {
  return (
    <main className="bg-zinc-50">
      <PageHero
        eyebrow="Legal"
        title="Terms of Service"
        description="The terms that govern your use of StorySeed."
      />

      <article className="prose prose-zinc mx-auto max-w-3xl px-6 py-20 lg:px-10">
        <p className="text-sm text-zinc-500">Last updated: March 10, 2026</p>

        <h2>1. Acceptance of Terms</h2>
        <p>
          By downloading, installing, or using StorySeed (&ldquo;the Software&rdquo;), you
          agree to be bound by these Terms of Service (&ldquo;Terms&rdquo;). If you do not
          agree, do not use the Software.
        </p>

        <h2>2. Description of Service</h2>
        <p>
          StorySeed is a local drawing engine that operates via the Model Context Protocol
          (MCP). It allows AI assistants to create, edit, and export images on your machine.
          The Software is provided in two tiers: Free and Pro.
        </p>

        <h2>3. License Grant</h2>
        <h3>3.1 Free Tier</h3>
        <p>
          We grant you a non-exclusive, non-transferable, revocable license to use StorySeed
          Free for personal or commercial purposes, subject to the feature limitations of the
          Free tier.
        </p>
        <h3>3.2 Pro Tier</h3>
        <p>
          Upon purchasing a Pro license, we grant you a non-exclusive, non-transferable license
          to use StorySeed Pro for personal or commercial purposes. The license is tied to a
          single license key and is valid for the duration of your subscription.
        </p>

        <h2>4. Your Content</h2>
        <p>
          You retain full ownership of all images, compositions, and creative works you produce
          using StorySeed. We claim no rights over your output. You are free to use, sell,
          distribute, or modify your creations without restriction.
        </p>

        <h2>5. Prohibited Use</h2>
        <p>You agree not to:</p>
        <ul>
          <li>Reverse engineer, decompile, or disassemble the Software</li>
          <li>Redistribute, sublicense, or resell the Software or license keys</li>
          <li>Use the Software for any activity that violates applicable law</li>
          <li>Circumvent or attempt to circumvent license validation mechanisms</li>
          <li>Share your Pro license key with unauthorized third parties</li>
        </ul>

        <h2>6. Payment and Refunds</h2>
        <p>
          Pro subscriptions are billed monthly through our payment provider (Creem). You may
          cancel your subscription at any time. Refund eligibility is governed by our payment
          provider&apos;s refund policy. Upon cancellation, your Pro features will remain
          active until the end of the current billing period.
        </p>

        <h2>7. Disclaimer of Warranties</h2>
        <p>
          StorySeed is provided &ldquo;as is&rdquo; and &ldquo;as available&rdquo; without
          warranties of any kind, whether express or implied, including but not limited to
          implied warranties of merchantability, fitness for a particular purpose, and
          non-infringement.
        </p>

        <h2>8. Limitation of Liability</h2>
        <p>
          To the maximum extent permitted by law, StorySeed and its creators shall not be
          liable for any indirect, incidental, special, consequential, or punitive damages, or
          any loss of profits or revenues, whether incurred directly or indirectly, or any loss
          of data, use, or goodwill arising out of your use of the Software.
        </p>

        <h2>9. Modifications to the Service</h2>
        <p>
          We reserve the right to modify, suspend, or discontinue any part of StorySeed at any
          time. We will make reasonable efforts to notify users of significant changes.
        </p>

        <h2>10. Changes to These Terms</h2>
        <p>
          We may update these Terms from time to time. Updated Terms will be posted on this
          page with a new &ldquo;Last updated&rdquo; date. Continued use of the Software after
          changes constitutes acceptance of the updated Terms.
        </p>

        <h2>11. Governing Law</h2>
        <p>
          These Terms shall be governed by and construed in accordance with the laws of the
          jurisdiction in which we operate, without regard to conflict of law principles.
        </p>

        <h2>12. Contact Us</h2>
        <p>
          If you have questions about these Terms, please contact us at{" "}
          <a href="mailto:support@omnidraw.dev" className="text-zinc-900 underline">
            support@omnidraw.dev
          </a>
          .
        </p>
      </article>
    </main>
  );
}
