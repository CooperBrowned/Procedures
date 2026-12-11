# Join my team's workspace from the invite link I was sent

**Who:** team member · **How often:** once per person · **Device:** phone, mostly ·
**Requirements:** WS-03 (v0.4), WS-06, AUTH-01, AUTH-09, D85

## Starting point

A new team member has never used Procedures. Someone pasted an invite link (`/join/<token>`) into the
team chat. They tap it on their phone and are signed out.

## Today

1. The link opens `/join/<token>`. Signed out, `App.svelte` shows the landing page
   (`web/src/routes/SignIn.svelte`): logo, tagline, **Sign in with Google**. Nothing says an invite
   is waiting. Tap **Sign in with Google**.
2. Google's account chooser (outside the app): pick the account.
3. The server sends them back to `/join/<token>` (`?return=` keeps the path). Join page
   (`web/src/routes/Join.svelte`): "You've been invited to **Rockets** as an **editor**", what the
   role can do, and **Not now** / **Join Rockets**. Tap **Join Rockets**.
4. The workspace page (`/w/<id>`, `web/src/routes/Workspace.svelte`): its procedure list, with small
   links to **Members**, **Parts** and **Stock**.

**Taps:** 3 (plus Google's own screens) · **Screens:** 4

The server no longer makes them a personal workspace, which is right. But the UI still assumes one:

- The next time they open the app, `/` is **Personal** (`Home.svelte`). It calls `GET /api/library`,
  which now answers 404, so the page shows the error text `no_personal_workspace` and **Try again**.
  The installed app always opens at `/` (`start_url` in `web/vite.config.ts`), so this is what they
  see every morning. The logo and the **Personal** tab go there too.
- **New procedure** on that page fails with "choose which workspace it goes in".
- **Not now** on the Join page also goes to `/`.

## Problems

- **New user:** the sign-in page doesn't mention the invite, so it looks like a generic site. After
  joining, every way "home" leads to an error page.
- **Veteran:** to get back to their team they tap **Workspaces**, then **Rockets**, every time.
- **Allowlist:** invite links don't get past the sign-up allowlist (WS-06, AUTH-09). A teammate
  outside the listed domains is refused, and the refusal page (`/?signin=invite-only`) drops the
  invite and says to "ask someone to share a procedure", which isn't the fix (an admin adding their
  email is).

## Proposed

1. The link opens a sign-in page that says **"Sign in to join a workspace"** (and the workspace's
   name, if the preview can be shown signed out). Tap **Sign in with Google**.
2. Google's chooser.
3. The Join page as today: what they're joining and as what role. Tap **Join Rockets**.
4. **Rockets Home** (navigation.md §4/§5). Rockets is now the device's current workspace, so opening
   the app tomorrow lands here too. A one-line empty-state hint on Home ("Your runs and recent items
   show up here") disappears once there's content.

**Taps:** 3 (new user) · 3 (veteran: it only happens once)

**Veteran shortcuts:** none needed; afterwards, the remembered workspace makes `/` go straight to
Rockets.

## Edge cases

- **Viewer link:** same path; Home hides the buttons that change things.
- **Already a member:** the Join page says so and offers **Open Rockets** (as today).
- **Bad link** (expired, used up, revoked, wrong domain): the Join page says why and to ask an admin
  for a new one (as today), and names the workspace's admins.
- **Refused by the allowlist:** keep the invite in the message: "This Google account can't create an
  account here. Ask a Rockets admin to add your email, then open the link again."
- **Offline:** sign-in needs a connection; the page should say so instead of failing at Google.

## Changes needed

- [ ] `/` goes to the last workspace used, then the most recently joined one, then Welcome
      (`App.svelte`, `Home.svelte`).
- [ ] Remember the current workspace per device when any `/w/:id` page opens.
- [ ] Join page **Not now** goes to `/` only once `/` is safe (`Join.svelte`).
- [ ] Sign-in page shows "Sign in to join a workspace" on `/join/…` (`SignIn.svelte`); optional
      signed-out name preview (`preview_invite` in `crates/worker/src/workspaces.rs`).
- [ ] Refused sign-up keeps the invite context and gives the right advice (`auth.rs`, `SignIn.svelte`).
