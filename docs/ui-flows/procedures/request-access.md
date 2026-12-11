# Ask for access to a procedure link, and grant it

**Who:** anyone given a link (requester) · owner (grants) · **How often:** occasionally ·
**Device:** either · **Requirements:** SHR-04, SHR-01, SHR-03, SHR-09, WS-04

## Starting point

Someone pasted `/p/…` in chat. The person who taps it isn't in the workspace and has no share. Or
a teammate who joined late follows an old link to a personal procedure.

## Today

**Requester** (`web/src/lib/components/NoAccess.svelte`, on any procedure, revision or folder URL):

1. "You need access. This procedure doesn't exist, or it hasn't been shared with you." Tap
   **Request access**. It shows "Request sent. The owner will see it next time they open
   Procedures." There's also **Go to Personal**.

**Owner** (`Notices.svelte`, checked every minute):

1. A 🔔 button with a count appears in the top bar. Tap it: "Access requests", each with the name,
   email and a link to the item.
2. **Allow viewing**, **Allow editing**, or **Dismiss**.

The requester isn't told the answer; they try the link again.

**Taps:** requester 1 · owner 2 · **Screens:** 1 each + dialog

## Problems

- **Only the owner sees requests.** In a team workspace, the owner may be one lead out of several,
  or gone. Admins and editors who could grant access never see it.
- **Go to Personal** is broken for anyone without a personal workspace (`/` errors since the server
  change).
- **Requester:** no answer comes back; no idea who was asked.
- **Teammate who should simply join the workspace** gets an item share instead; the owner can't
  say "join Rockets instead".
- The 🔔 is the only notice in the app and only appears when there's something, so a new owner
  doesn't know what it is.

## Proposed

1. **Requester:** the same page (it must not reveal the title, SHR-04). **Request access** →
   "Request sent to the people who manage it." **Go to Home** instead of Personal.
2. The request goes to the owner **and** to the editors and admins of the item's workspace.
3. **Granter:** the 🔔 opens the list as today, with **Allow viewing**, **Allow editing**,
   **Dismiss**, and, for workspace admins, **Invite to Rockets instead** (copies an invite link).
4. When granted, the requester's next visit shows the item; a notice "Ana gave you access to Arm the
   flight computer" appears in their own 🔔.

**Taps:** requester 1 · granter 2 (new user and veteran)

**Veteran shortcuts:** none needed.

## Edge cases

- **Already has access** (e.g. joined meanwhile): the page reloads into the item (as today).
- **Item doesn't exist:** same page, same wording (no leak).
- **Offline:** **Request access** needs a connection; say so.
- **Phone:** the 🔔 sits in the top bar; the dialog is full screen.

## Changes needed

- [ ] Send requests to workspace editors and admins too (`sharing.rs`, notices query).
- [ ] **Go to Home** instead of **Go to Personal** (`NoAccess.svelte`).
- [ ] Notify the requester when granted (`Notices.svelte`, a new notice type).
- [ ] **Invite to Rockets instead** for admins (`Notices.svelte`).
