# Procedures

Write step-by-step procedures, lock revisions, and execute them as runs with full traceability, online or offline. Rust on Cloudflare Workers (Durable Objects, D1, R2) with a Svelte PWA.

- Spec and compliance matrix: [docs/requirements.md](docs/requirements.md)
- Build plan and status: [docs/milestones.md](docs/milestones.md)

## Prerequisites

- Rust stable with the wasm target: `rustup target add wasm32-unknown-unknown`
- `cargo install worker-build`
- Node 24

## Local development

```bash
npm install
npm --prefix web install
npm --prefix web run build                # PWA → web/dist (served by wrangler)
npx wrangler d1 migrations apply procedures --local
cp .dev.vars.example .dev.vars            # then fill it in (see below)
npx wrangler dev                          # builds the Worker, serves http://localhost:8787
```

`.dev.vars` holds `GOOGLE_CLIENT_ID`, `GOOGLE_CLIENT_SECRET` and `INITIAL_ADMIN_EMAILS` (comma-separated). It is gitignored; this repo is public, so never commit those values. The Google OAuth client needs `http://localhost:8787/auth/google/callback` as an authorized redirect URI.

For UI work with hot reload, run `npm --prefix web run dev` alongside `wrangler dev`, set `APP_ORIGIN=http://localhost:5173` in `.dev.vars`, and add `http://localhost:5173/auth/google/callback` to the OAuth client.

## Tests

```bash
cargo test -p procedures-core
cargo clippy --workspace --all-targets -- -D warnings
npm --prefix web run check
npm --prefix web test
npm run test:integration                  # API suite: starts its own wrangler dev on :8799 with tests/test.env
```

## Deploy (later)

```bash
npx wrangler d1 create procedures         # put the id in wrangler.toml
npx wrangler d1 migrations apply procedures --remote
npx wrangler secret put GOOGLE_CLIENT_SECRET
npx wrangler secret put INITIAL_ADMIN_EMAILS
npx wrangler deploy
```

Set `APP_ORIGIN` to the production origin and route the Worker to the custom domain.
