# Add someone to the workspace by email

**Who:** workspace admin · **How often:** occasionally · **Device:** desktop mostly ·
**Requirements:** WS-05, WS-07, WS-13, AUTH-01, AUTH-09

## Starting point

An admin knows a person's email and wants them in the workspace, maybe before they've ever signed
in. This is also the way in for someone the sign-up allowlist would refuse.

## Today

Assumed start: the workspace page (`/w/<id>`, `Workspace.svelte`).

1. Tap **Members & invite links**: `/w/<id>/members` (`Members.svelte`).
2. In the box **Add someone by email**, type the address; pick **Editor** (default) or **Viewer**.
3. Tap **Add**: a toast "Added *email*", and they appear in the list. Someone who hasn't signed in
   yet shows "Hasn't signed in yet".

Hint under the form: "People who haven't signed in yet join when they first do. To make someone an
admin, add them first, then change their role."

**Taps:** 2 (plus typing) · **Screens:** 2

The app sends no email (AUTH-01), so the admin has to tell the person separately. When that person
first signs in, they land on `/`, which errors without a personal workspace, instead of in the
workspace they were added to.

## Problems

- **New user (admin):** nothing says the person won't be told. **Add** looks like it sends an invite.
- **New user (added person):** they arrive at an error page, with no sign they've been added anywhere.
- **Veteran:** fine. Adding several people means one at a time.

## Proposed

1. **More** › **Members & invite links**.
2. Type the email (or several, separated by commas or new lines), pick the role, tap **Add**.
3. The toast says "Added. They aren't notified: send them the app's address." with **Copy address**.

When the person first signs in, they land in this workspace's **Home** (navigation.md §5: most
recently joined), not Welcome.

**Taps:** 2 (new user) · 2 (veteran, several at once)

**Veteran shortcuts:** paste a list of emails; the role remembered from last time.

## Edge cases

- **Already a member:** today the server refuses with "they're already a member (editor); change
  their role instead", shown in red above the form. Fine; with several emails, report it per email.
- **Not an email:** "that isn't an email address" (server); check it in the box before sending.
- **Admin role:** not offered here (WS-07); the hint stays.
- **Pending member:** **Remove** works before they sign in, so a typo is easy to undo.
- **Viewer/editor:** no form; the list only.
- **Offline:** needs a connection.

## Changes needed

- [ ] Toast text that says nobody is notified, with **Copy address** (`Members.svelte`).
- [ ] Accept several emails at once (`Members.svelte`; one call each or a batch endpoint in
      `crates/worker/src/workspaces.rs`).
- [ ] First sign-in lands in the workspace they were added to (the `/` landing rule, `App.svelte`).
