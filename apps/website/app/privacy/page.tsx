import { PageHero } from "@/components/page-hero";

export default function PrivacyPage() {
  return (
    <main className="bg-zinc-50">
      <PageHero
        eyebrow="Legal"
        title="Privacy Policy"
        description="How StorySeed collects, uses, and protects your information."
      />

      <article className="prose prose-zinc mx-auto max-w-3xl px-6 py-20 lg:px-10">
        <p className="text-sm text-zinc-500">Last updated: March 10, 2026</p>

        <h2>1. Introduction</h2>
        <p>
          StorySeed (&ldquo;we&rdquo;, &ldquo;us&rdquo;, or &ldquo;our&rdquo;) is a local
          drawing engine that runs on your machine via the Model Context Protocol (MCP). We
          are committed to protecting your privacy and being transparent about how we handle
          data.
        </p>

        <h2>2. Data We Collect</h2>
        <h3>2.1 Local Usage</h3>
        <p>
          StorySeed runs entirely on your local machine. Your drawings, compositions, project
          files, and image assets are stored locally and are never uploaded to our servers.
        </p>
        <h3>2.2 License Validation</h3>
        <p>
          If you use the Pro tier, StorySeed sends a minimal license key validation request to
          our licensing service. This request contains only your license key and a
          machine-generated identifier. No drawing data, project content, or personal files
          are transmitted.
        </p>
        <h3>2.3 Website Analytics</h3>
        <p>
          Our website may use standard analytics tools to understand traffic patterns. These
          tools may collect anonymized data such as page views, referral sources, browser type,
          and approximate location. No personally identifiable information is collected through
          analytics.
        </p>
        <h3>2.4 Purchase Information</h3>
        <p>
          When you purchase a Pro license, payment is processed by our third-party payment
          provider (Creem). We receive your email address and license key but do not store
          credit card numbers or other payment details.
        </p>

        <h2>3. How We Use Your Data</h2>
        <ul>
          <li>License validation to enable Pro features</li>
          <li>Sending license keys and purchase confirmations via email</li>
          <li>Improving our website and documentation based on aggregate analytics</li>
          <li>Responding to support requests you initiate</li>
        </ul>

        <h2>4. Data Sharing</h2>
        <p>
          We do not sell, rent, or share your personal information with third parties except:
        </p>
        <ul>
          <li>Payment processing through our payment provider (Creem)</li>
          <li>When required by applicable law or legal process</li>
        </ul>

        <h2>5. Data Security</h2>
        <p>
          We use industry-standard security measures to protect any data we handle. Since
          StorySeed runs locally, your creative data never leaves your machine unless you
          explicitly export and share it yourself.
        </p>

        <h2>6. Cookies</h2>
        <p>
          Our website may use essential cookies for functionality and analytics cookies to
          understand site usage. You can disable cookies in your browser settings at any time.
        </p>

        <h2>7. Children&apos;s Privacy</h2>
        <p>
          StorySeed is not directed at children under 13. We do not knowingly collect personal
          information from children under 13. If we learn that we have collected such
          information, we will promptly delete it.
        </p>

        <h2>8. Your Rights</h2>
        <p>
          Depending on your jurisdiction, you may have the right to access, correct, or delete
          your personal data. To exercise these rights, contact us at the email below.
        </p>

        <h2>9. Changes to This Policy</h2>
        <p>
          We may update this Privacy Policy from time to time. Changes will be posted on this
          page with an updated &ldquo;Last updated&rdquo; date.
        </p>

        <h2>10. Contact Us</h2>
        <p>
          If you have questions about this Privacy Policy, please contact us at{" "}
          <a href="mailto:support@omnidraw.dev" className="text-zinc-900 underline">
            support@omnidraw.dev
          </a>
          .
        </p>
      </article>
    </main>
  );
}
