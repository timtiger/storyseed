# StorySeed Website

First static website app for StorySeed.

Stack:

- Next.js
- React
- Tailwind CSS
- shadcn-style component layer

Current scope:

- landing page
- product positioning
- install workflow summary
- roadmap / future page structure

## Local Commands

Install dependencies:

```powershell
npm install
```

Start local development:

```powershell
npm run dev
```

Build static output:

```powershell
npm run build
```

Notes:

- this app is intentionally isolated from the Rust workspace
- the current site is static-first via `output: "export"`
- future pages can add pricing, docs, examples, and payment entry without changing repo boundaries
