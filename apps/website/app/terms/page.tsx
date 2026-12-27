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
        <p className="text-sm text-zinc-500">Last updated: December 27, 2026</p>

        <h2>1. Acceptance of Terms</h2>
        <p>
          By downloading, installing, or using StorySeed (&ldquo;the Software&rdquo;), you
          agree to be bound by these Terms of Service (&ldquo;Terms&rdquo;). If you do not
          agree, do not use the Software.
        </p>

        <h2>2. StorySeed</h2>
        <p>StorySeed is a free, open-source drawing engine for MCP clients.</p>

        <h2>3. Software license</h2>
        <p>StorySeed is distributed under the MIT license. Third-party components retain their own licenses.</p>

        <h2>4. Your Content</h2>
        <p>
          You retain full ownership of all images, compositions, and creative works you produce
          using StorySeed. We claim no rights over your output. You are free to use, sell,
          distribute, or modify your creations without restriction.
        </p>

        <h2>5. Acceptable use</h2>
        <p>Use StorySeed in accordance with applicable law.</p>

        <h2>6. Disclaimer of Warranties</h2>
        <p>
          StorySeed is provided &ldquo;as is&rdquo; and &ldquo;as available&rdquo; without
          warranties of any kind, whether express or implied, including but not limited to
          implied warranties of merchantability, fitness for a particular purpose, and
          non-infringement.
        </p>

        <h2>7. Limitation of Liability</h2>
        <p>
          To the maximum extent permitted by law, StorySeed and its creators shall not be
          liable for any indirect, incidental, special, consequential, or punitive damages, or
          any loss of profits or revenues, whether incurred directly or indirectly, or any loss
          of data, use, or goodwill arising out of your use of the Software.
        </p>

        <h2>8. Modifications to the Service</h2>
        <p>
          We reserve the right to modify, suspend, or discontinue any part of StorySeed at any
          time. We will make reasonable efforts to notify users of significant changes.
        </p>

        <h2>9. Changes to These Terms</h2>
        <p>
          We may update these Terms from time to time. Updated Terms will be posted on this
          page with a new &ldquo;Last updated&rdquo; date. Continued use of the Software after
          changes constitutes acceptance of the updated Terms.
        </p>

        <h2>10. Governing Law</h2>
        <p>
          These Terms shall be governed by and construed in accordance with the laws of the
          jurisdiction in which we operate, without regard to conflict of law principles.
        </p>

        <h2>11. Contact Us</h2>
        <p>
          If you have questions about these Terms, please use the support channel provided with your software.
        </p>
      </article>
    </main>
  );
}
