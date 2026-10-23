# Deploying

Procedures runs on the Cloudflare **Workers Free** plan (PLAT-01). Deploys run from GitHub Actions
(`.github/workflows/deploy.yml`, started by hand). Nothing account-specific lives in this repo:
IDs, hostnames and tokens are GitHub Actions secrets and Cloudflare Worker secrets.

Everything below is done in web dashboards; no local Cloudflare login is needed.

## One-time setup

### 0. Check CI is green

GitHub → **Actions** → the latest **CI** run on `main` should pass. The deploy runs the domain
tests too, but don't deploy over a red CI.

### 1. Cloudflare: database and storage

In the [Cloudflare dashboard](https://dash.cloudflare.com):

1. **Storage & databases → D1 SQL database → Create database.** Name it `procedures`. Copy its
   **Database ID** (shown on the database's page).
2. **R2 object storage.** Enable R2 if you haven't. Cloudflare may ask for a payment method even
   for the free tier (10 GB free; the app stops uploads at 98%, IMG-08). Then **Create bucket** named
   `procedures-images`, with the default settings (private).
3. Note your **Account ID**: Workers & Pages overview, right-hand column (or the URL after
   `dash.cloudflare.com/`).

### 2. Cloudflare: an API token for deploying

**My profile → API tokens → Create token → "Edit Cloudflare Workers" template**, then:

- Under **Permissions**, add **Account → D1 → Edit**. The template already has Workers Scripts,
  R2 Storage and Workers Routes.
- **Account resources:** your account. **Zone resources:** the domain the app will live on.
- Create, and copy the token. It is shown only once.

If a deploy later fails with an authorization error about the custom domain, edit the token and add
**Zone → DNS → Edit** for that domain.

### 3. Pick the app's address

A new subdomain of a domain already on your Cloudflare account, for example
`procedures.example.com`. Don't create a DNS record for it; the deploy creates it. A hostname that
already has a DNS record can't be used.

### 4. Google sign-in

[Google Cloud console](https://console.cloud.google.com) → **Google Auth Platform → Clients** →
your client:

- **Authorised JavaScript origins:** add `https://<your host>`.
- **Authorised redirect URIs:** add `https://<your host>/auth/google/callback`.

Under **Audience**: while the app is in **Testing**, only the accounts listed as test users can
sign in. Add the people who'll use it, or publish the app.

### 5. GitHub: secrets for the deploy

Repository → **Settings → Secrets and variables → Actions**.

**Secrets** tab → New repository secret, for each:

| Name | Value |
|---|---|
| `CLOUDFLARE_API_TOKEN` | the token from step 2 |
| `CLOUDFLARE_ACCOUNT_ID` | your account ID |
| `D1_DATABASE_ID` | from step 1 |
| `GOOGLE_CLIENT_ID` | the OAuth client ID |

**Variables** tab → New repository variable:

| Name | Value |
|---|---|
| `APP_HOST` | the host from step 3, e.g. `procedures.example.com` (no `https://`) |

## Deploy

GitHub → **Actions → Deploy → Run workflow** (branch `main`). It:

1. runs the domain tests;
2. builds the web app and the Worker;
3. creates or updates the D1 tables (migrations);
4. deploys the Worker with your custom domain (HTTPS and HSTS, PLAT-02);
5. checks that `https://<your host>/api/health` answers.

The first run takes about 10 minutes, mostly compiling.

## After the first deploy: Worker secrets

Cloudflare dashboard → **Workers & Pages → procedures → Settings → Variables and secrets → Add**.
Choose type **Secret** for each (plain-text variables would be replaced by the next deploy):

| Name | Value |
|---|---|
| `GOOGLE_CLIENT_SECRET` | the OAuth client secret |
| `INITIAL_ADMIN_EMAILS` | comma-separated Google emails of the first admins (ORG-05) |
| `CF_API_TOKEN` | optional: a token with only **Account Analytics → Read**, for the admin quota dashboard (PLAT-05) |
| `SUPPORT_EMAIL` | the contact address shown on `/privacy` and `/terms` (Google's consent-screen review expects one) |
| `OPERATOR_NAME` | optional: who runs the site, named as "we" on `/privacy` and `/terms` |
| `ALLOWED_SIGNUPS` | optional: who may create an account (AUTH-09), comma-separated emails and `@domain`s, e.g. `@yourcompany.com, contractor@example.com`. Domains match exactly (no subdomains). Initial admins, anyone something has been shared with by email, and existing accounts always get in. **Unset means anyone with a Google account can sign up.** |

Secrets take effect immediately; no redeploy needed. Sign-in fails with "GOOGLE_CLIENT_SECRET not
configured" until the first one is set.

## Check it

- Open `https://<your host>` and sign in with an admin email. **Admin** should be in the top bar.
- Admin page: the quota dashboard shows image storage; the other numbers appear once `CF_API_TOKEN`
  is set.
- On your phone: open the site, use it once, then **Install** from Chrome's menu. Turn on airplane
  mode, close it and open it again; it should open with your procedures.

## Later deploys

Push to `main`, wait for CI, then **Actions → Deploy → Run workflow** again. Migrations are applied
automatically, and data, secrets and the domain carry over.
