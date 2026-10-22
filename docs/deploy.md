# Deploying

Procedures runs on the Cloudflare Workers Free plan (PLAT-01). Deploys run from GitHub Actions
(`.github/workflows/deploy.yml`, started by hand). Nothing account-specific lives in this public
repo. IDs, hostnames and tokens are GitHub environment secrets and Worker secrets.

## One-time setup

Do these yourself, in your own accounts.

1. **Cloudflare resources** (from a terminal logged in with `npx wrangler login`):
   ```bash
   npx wrangler d1 create procedures
   npx wrangler r2 bucket create procedures-images
   ```
   Note the D1 `database_id` that the first command prints.

2. **Google OAuth client**: in Google Cloud → Google Auth Platform → Clients, add
   `https://<your host>/auth/google/callback` as an authorised redirect URI and
   `https://<your host>` as a JavaScript origin.

3. **Worker secrets** (stored by Cloudflare, never in the repo):
   ```bash
   npx wrangler secret put GOOGLE_CLIENT_SECRET
   npx wrangler secret put INITIAL_ADMIN_EMAILS
   npx wrangler secret put CF_API_TOKEN
   ```
   - `INITIAL_ADMIN_EMAILS` is a comma-separated list of Google emails (ORG-05).
   - `CF_API_TOKEN` is optional. It feeds the admin quota dashboard (PLAT-05), so give it only
     **Account Analytics: Read**.

4. **GitHub**: Settings → Environments → create `production`, then add:

   | Kind | Name | Value |
   |---|---|---|
   | Secret | `CLOUDFLARE_API_TOKEN` | Token with *Workers Scripts: Edit*, *D1: Edit*, *Workers R2 Storage: Edit*, *Workers Routes / Custom Domains: Edit* for your account and zone |
   | Secret | `CLOUDFLARE_ACCOUNT_ID` | Your account id |
   | Secret | `D1_DATABASE_ID` | From step 1 |
   | Secret | `GOOGLE_CLIENT_ID` | The OAuth client id |
   | Variable | `APP_HOST` | e.g. `procedures.example.com` (a hostname in a zone on your Cloudflare account) |

   Protecting the environment with required reviewers is a good idea.

## Deploying

Actions → **Deploy** → *Run workflow*. The workflow:

1. runs the domain tests;
2. builds the PWA and the Worker;
3. applies D1 migrations;
4. deploys with the custom domain, which gives HTTPS and HSTS (PLAT-02);
5. checks `/api/health`.

## Checks after the first deploy

- Sign in with an admin email and open **Admin**. The quota dashboard shows live numbers once
  `CF_API_TOKEN` is set.
- The storage meter in Settings should read close to 0 B of 10 GB.
- Install the app on a phone (Add to Home Screen), open a procedure, go offline, and check that it
  still opens.
