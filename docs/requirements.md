---
title: Procedures — Requirements & Compliance Specification
version: 0.3
date: 2026-12-10
owner: Cooper
status: Draft — v0.3 adds Part II (inventory, §20–§30); remaining [ASSUMED] items in §19 stand unless overturned
---

# Procedures — Requirements & Compliance Specification

## 0. How to read this document

- **Requirement IDs** (`AUTH-01`, `RUN-07`, …) are stable. Code, tests, and issues reference them.
- **SHALL** = mandatory for v1. **SHOULD** = expected unless there's a recorded reason not to. **MAY** = optional / future.
- Every SHALL has an acceptance test in the **Compliance Matrix (§18)**. The app is "done" when every row in §18 passes.
- Items marked **[ASSUMED]** are decisions I made to fill a gap. They're listed again in §19 so you can overturn them.
- Cloudflare free-tier numbers are current as of the date above and **must be re-verified at deploy time** (§15).

---

## 1. Purpose & scope

A collaborative, offline-capable web app for writing step-by-step **procedures** and executing them as **runs**, with full traceability of every action taken during a run.

**Users:** Cooper and his teams (e.g. a university rocket team). Small number of users (target ≤ 200 accounts, ≤ 30 concurrent).

**In scope (v1):** Google sign-in, admin-defined domain-based orgs, Google-Docs-style sharing and folders, real-time collaborative procedure authoring, revision locking, runs with multi-type verification, offline run execution with sync, immutable history and audit log, Markdown export/import, full mobile UI as an installable PWA.

**Added in v0.3 (Part II, §20–§30):** workspaces as the container and sharing unit for everything; a parts catalog with auto-generated part numbers, revisions, parameters, units and suppliers; BOMs; locations and hash-chained stock; procedures that make, consume, install and remove parts; labels, scanning and traceability; CSV and part-bundle import/export. Inventory is online-only.

**Out of scope (v1):** Email/password accounts, saving photos to the device photo library, native iOS/Android apps, notifications/reminders (including deadline alerts), branching/conditional steps, importing runs, PDF export, billing or usage-metering consoles (the org admin page in ORG-05 is in scope), rich text verification (formats/regex/dropdowns/signatures).

---

## 2. Glossary

| Term | Meaning |
|---|---|
| **Procedure** | A named document family containing one or more revisions. Sharing applies to the whole procedure. |
| **Revision (rev)** | One version of a procedure, lettered A, B, C … Z, AA, AB … Either **Draft** (editable) or **Locked** (permanently read-only). |
| **Run** | One execution instance of a single **locked** revision. Holds all data captured while performing it. |
| **Node** | A **step** (level 1) or **substep** (level 2). |
| **Verification** | An input attached to a node: checkbox, text, number, or image. A node has 0..N verifications. |
| **Resolved** | A node that is either **Completed** or **Skipped**. |
| **Issue** | A recorded problem on a run: an out-of-range number, a skipped node, or a post-sync discrepancy (§10.6). |
| **Event** | An immutable record of one action. All run state is derived from events. |
| **HLC** | Hybrid Logical Clock timestamp. Used to order events across devices (§10.3). |
| **Org** | An admin-created group defined by one or more email domains. Users whose verified email is on one of those domains are members (§4). |
| **Admin** | A system-level user who can create and edit orgs. Not a per-procedure role. |
| **Inactive** | Soft-deleted. Hidden from default lists and searches, but still retrievable. Nothing is ever hard-deleted. |
| **Workspace** | The container for procedures, folders, parts and stock, with its own members and roles (§20). |
| **Part** | A definition of a thing: designed (revisioned) or catalog (off-the-shelf) (§21). |
| **IPN** | Internal part number, e.g. `S00012B`, written with its category beside it: `S00012B · 27LAV` (§22). The 5-digit number is the identity; the category can change. |
| **Stock item** | Physical quantity of a part at a location: a serial unit, a lot, or an untracked quantity (§24). |
| **Mix** | A designed part that is made and used up inside one run and never held in stock (PART-03). |
| **Ledger** | A workspace's append-only, hash-chained record of part and stock changes (STK-11). |

---

## 3. Accounts & authentication (`AUTH`)

- **AUTH-01** **Google sign-in SHALL be the only way to sign in** (OpenID Connect, authorization code flow with PKCE). There are no passwords, so the system sends no email.
- **AUTH-02** *(Removed in v0.2: email/password accounts.)*
- **AUTH-03** *(Removed in v0.2: covered by AUTH-04.)*
- **AUTH-04** A Google account SHALL be allowed to sign in only if the ID token's `email_verified` claim is true. The user's identity key is the Google `sub` claim; the email is an attribute.
- **AUTH-05** *(Removed in v0.2: no account linking needed.)*
- **AUTH-06** Sessions SHALL use HttpOnly, Secure, SameSite=Lax cookies. Session lifetime SHALL be long enough to support offline use (**[ASSUMED]** 30 days, sliding). Offline actions taken under a session that later expires SHALL still sync after the user re-authenticates as the same user.
- **AUTH-07** Users SHALL have a display name (defaults to the Google name, editable) and an email, which is refreshed from Google on each sign-in and can't be edited in the app.
- **AUTH-08** Signing out with unsynced changes SHALL show a blocking warning listing the count of unsynced changes.
- **AUTH-09** A deployment MAY restrict who can create an account with a sign-up allowlist (`ALLOWED_SIGNUPS`: exact emails and `@domain` entries, configured outside the repo). When it is set, a Google account that has no account yet SHALL be allowed to sign in only if its email is listed, its domain is listed (exact match, as ORG-01), it is an initial admin (ORG-05), or a procedure or folder has been shared with its email (SHR-03). Everyone else SHALL be refused before any account or session is created, shown an invite-only message, and the refusal audited (AUD-01). Existing accounts are never locked out by the allowlist. When it is unset, anyone may sign up.

---

## 4. Organizations (`ORG`)

- **ORG-01** Orgs SHALL exist only when an **admin creates them**. An org has a name and a list of one or more email domains, matched exactly (no automatic subdomain or Public Suffix List matching). A user is a member of an org if their verified email domain is on its list. A domain belongs to at most one org.
- **ORG-02** The system SHALL be seeded with exactly one org: **University of Maryland**, domains `umd.edu` and `terpmail.umd.edu`.
- **ORG-03** Users whose domain isn't on any org's list (including all consumer domains such as gmail.com) SHALL be in no org. For them, "share with my org" and run assignment are unavailable. They can still share with individual emails and receive shares.
- **ORG-04** Org membership SHALL be recomputed on every sign-in and whenever an admin changes an org's domain list. Org-wide grants follow membership automatically.
- **ORG-05** Admins SHALL be able to create orgs, rename them, add and remove domains, and grant or revoke admin to other users through an in-app admin page. The initial admins are set by deploy configuration (`INITIAL_ADMIN_EMAILS`, a comma-separated list of Google emails, kept out of the public repo). All admin actions are audited.
- **ORG-06** Admin status SHALL NOT grant access to any procedure, folder, or run. Admins see content only through normal sharing.

---

## 5. Sharing, access & folders (`SHR`)

### 5.1 Roles

| Role | Can do |
|---|---|
| **Viewer** | See the procedure, all revisions, all runs, all comments, all history and audit entries; export Markdown. **Cannot comment.** |
| **Editor** | Everything a viewer can, plus: edit drafts, create revisions, lock revisions, create runs, execute runs (complete/undo/skip), comment on runs, assign runs, mark items inactive, share with others at ≤ Editor. |
| **Owner** | Everything an editor can, plus: transfer ownership. Exactly one owner per procedure and per folder. |

- **SHR-01** Access SHALL be granted per **procedure** (all revisions and runs) or per **folder** (everything inside, recursively). Effective role = highest role from any grant path. *(Amended v0.3: folders are retired, SHR-06; access is per procedure, plus workspace membership, WS-04.)*
- **SHR-02** A procedure or folder SHALL be shareable with: (a) specific people by email (any email, in or out of org), (b) the owner's whole org, at a chosen role, (c) **everyone** — any signed-in user, **view-only**. *(Amended v0.3: (b) is removed; workspaces replace org sharing, WS-11.)*
- **SHR-03** Sharing by email with someone who has no account SHALL create a pending grant that activates the first time that email signs in with Google.
- **SHR-04** Every procedure, revision, and run SHALL have a stable, human-shareable URL (e.g. `/p/{procId}`, `/p/{procId}/rev/C`, `/r/{runId}`). Opening a URL without access SHALL show a "request access" page, and SHALL NOT leak the title. **[ASSUMED]** Request-access is an in-app notice to the owner, not an email.
- **SHR-05** Each user SHALL have a private space (**My Procedures**). Items there are visible only to the user unless shared. *(Amended v0.3: this is now the personal workspace, WS-03.)*
- **SHR-06** Users SHALL be able to create folders (nested), move procedures between folders they can edit, and share folders. *(Amended v0.3: folders are retired. Procedures and runs are filed under the workspace's categories instead, PROC-03, RUN-24. Existing folders are kept, unused and inactive; before that, each share on a folder or a folder above a procedure became the same share on the procedure (the higher role winning), and each such folder's owner an editor of it, so nobody lost access.)*
- **SHR-07** The UI SHALL provide a **Shared with me** view listing all procedures and folders shared with the user that aren't in their own space. *(Amended v0.3: procedures only, SHR-06.)*
- **SHR-08** Revoking access SHALL take effect on the server immediately. Data already cached on a revoked user's device SHALL be purged on next sync, and any offline events they submit after revocation SHALL be rejected and audited (not silently dropped).
- **SHR-09** All sharing changes SHALL be recorded in the audit log.

---

## 6. Procedures & revisions (`PROC`, `REV`)

- **PROC-01** A user SHALL be able to create a procedure (title, optional description) in their space or in a folder where they are an editor. It starts with Rev A as a draft. *(Amended v0.3: in a workspace where they are an editor, optionally filed under a category, PROC-03.)*
- **PROC-02** Procedures SHALL be markable **inactive** (and reactivated) by editors. Inactive procedures are hidden from default lists/search but reachable by a "Show inactive" filter and by direct URL.
- **PROC-03** *(Added v0.3.)* A procedure MAY be filed under one category of its workspace's current category tree (the tree parts use, IPN-05), on creation, on import (where the list being browsed is) or later by an editor; filing is optional and can be undone. The Procedures list SHALL browse by category like Parts: the categories under the current one first, each with how many procedures are filed in or under it, breadcrumbs back up, then the procedures filed in or under it; a **Not filed** row lists the rest. A category with procedures or runs filed under it SHALL stay (IPN-06). A new year's tree carries filings over to the copied categories (IPN-07). Moving a procedure to another workspace leaves it and its runs not filed. Filing is recorded in the procedure's activity.
- **PROC-04** *(Added v0.3.)* Every procedure SHALL have a **procedure number** written like a designed part's IPN: `P00001A`, the workspace's procedure letter (default `P`, set by admins, different from the part kind letters, fixed once the first procedure is numbered), its number and a revision letter. The number SHALL come from the workspace's part counter (IPN-02), so a bare number names one part or procedure. It never changes and is never reused, except that a procedure moved to another workspace (WS-10) takes a number there and keeps its old one as a **former number**. Procedures numbered before this were numbered once, in the order they were created. Lists and pages SHALL show it (the current revision's, `P00001B`, on the procedure; each revision's on that revision), and search SHALL find a procedure by its number with or without a revision, a former number, or the bare number.
- **REV-01** A procedure SHALL have at most **one** draft revision at any time.
- **REV-02** A new revision SHALL only be creatable when the **latest** revision is locked. The new draft SHALL start as a copy of the latest locked revision's content.
- **REV-03** Revision letters SHALL be assigned sequentially: A … Z, AA … AZ, BA …. **[ASSUMED]** A draft made inactive keeps its letter, and the next draft gets the next letter (gaps are visible and explained in history).
- **REV-04** Any editor SHALL be able to lock a draft. Locking SHALL require a confirmation dialog containing the words **THIS CANNOT BE UNDONE** in large type, the revision letter, and an explicit confirm action. The dialog SHALL appear every time.
- **REV-05** A locked revision SHALL be permanently immutable: no edits to content, structure, verifications, or instructional images by any user or API. The server SHALL enforce this regardless of the client.
- **REV-06** Each locked revision SHALL store a content hash (SHA-256 of its canonical serialized form). Runs record this hash.
- **REV-07** Every locked revision SHALL remain runnable regardless of newer revisions. The UI SHALL show "Superseded by Rev X" on older revisions without blocking runs.
- **REV-08** Drafts and locked revisions SHALL be markable inactive. They SHALL NOT be deletable. An inactive locked revision's existing runs remain fully accessible.
- **REV-09** **[ASSUMED]** Runs can't be started from an inactive revision.

---

## 7. Procedure authoring (`EDIT`)

### 7.1 Structure

- **EDIT-01** A revision SHALL contain an ordered list of **steps**. Each step MAY contain an ordered list of **substeps**. There are no deeper levels.
- **EDIT-02** Each node SHALL have: a title (plain text, ≤ 200 chars), Markdown instructions (≤ 50,000 chars), 0..N instructional images, and 0..N verifications.
- **EDIT-03** Nodes SHALL be addable, deletable (while draft), reorderable by drag-and-drop on desktop and mobile, and promotable/demotable between step and substep where structurally valid. Demoting a step that has substeps SHALL be blocked with an explanation.
- **EDIT-04** Steps and substeps SHALL be numbered automatically (1, 1.1, 1.2, 2 …) in the UI and exports.

### 7.2 Markdown instructions

- **EDIT-05** Instructions SHALL support CommonMark plus GFM tables, task-list rendering (display only), and fenced code blocks.
- **EDIT-06** Raw HTML in Markdown SHALL NOT be rendered. All rendered output SHALL pass through a sanitizer with an allowlist. Links SHALL open with `rel="noopener noreferrer"`, and only `http`, `https`, and `mailto` schemes are allowed.
- **EDIT-07** Instructional images SHALL be insertable by upload or paste, stored in object storage, and referenced from the Markdown. They SHALL be compressed per §11. Images SHALL be viewable full-screen with pinch-zoom on mobile.

### 7.3 Verifications (definition)

- **EDIT-08** A node SHALL support any number and any mix of verification types: **checkbox**, **text**, **number**, **image**. Example that MUST be expressible: 12 image verifications (9 required, 3 optional), 3 numbers, 1 text, 1 checkbox on a single node. *(Amended v0.3: plus a fifth type, **part**, MAKE-04.)*
- **EDIT-09** Each verification SHALL have a label and an **Optional** toggle, **off by default** (i.e. required).
- **EDIT-10** Number verifications SHALL have: optional min, optional max (inclusive), optional unit label (free text), optional target value (display only), and decimal-places hint. Min ≤ max is enforced.
- **EDIT-11** Image verifications SHALL allow one or more images per verification. **[ASSUMED]** An image verification is satisfied by ≥ 1 image.
- **EDIT-12** A node with zero verifications is completed by a single **Complete** action.

### 7.4 Real-time collaboration

- **EDIT-13** Multiple users SHALL be able to edit the same draft simultaneously, seeing each other's changes within **≤ 1 s p95** on a normal connection, including character-by-character text edits.
- **EDIT-14** Draft editing SHALL use a CRDT (Yjs on the client, `yrs` on the server) so concurrent edits merge without loss.
- **EDIT-15** The editor SHALL show presence: who is in the document and which node each person is editing.
- **EDIT-16** Draft editing is **online-only**. When offline, drafts SHALL be read-only with a clear banner. Locked revisions SHALL be fully readable offline (§10).
- **EDIT-17** Draft version history SHALL be retained (periodic CRDT snapshots, at minimum one per editing session per user) and viewable. Restoring a snapshot creates a new edit, not a rewrite of history.

### 7.5 Reuse

- **EDIT-18** Users SHALL be able to **import steps** from any procedure revision they can view: pick steps/substeps in a picker and insert them at a position. Imported content is copied (including instructional images and verifications), not linked.
- **EDIT-19** Users SHALL be able to **copy and paste** one or more steps, substeps, or mixed selections within and between drafts, including across browser tabs. The clipboard SHALL carry a structured format and a Markdown fallback (pasting into a plain text editor yields readable Markdown).
- **EDIT-20** Pasting substeps at step level SHALL convert them to steps. Pasting a step that has substeps at substep level SHALL be rejected with an explanation.
- **EDIT-21** A revision SHALL be previewable as a run: the run screen with the revision's current content (a draft's latest edits), behaving exactly as a run does (the same completion, skip and range rules), where nothing is saved or sent and no run is created.
- **EDIT-22** In the editor, each step SHALL show the comments made on that step in earlier runs of the procedure (any revision; step ids carry over, REV-02): who, which run (linked), when, the text and photos. Read-only, collapsed until opened, and absent when there are none. Hidden comments and inactive runs are left out. Anyone who can view the procedure sees them.

---

## 8. Runs (`RUN`)

### 8.1 Lifecycle

- **RUN-01** An editor SHALL be able to create a run from any active **locked** revision, online or offline. Creating a run from a draft SHALL be impossible (UI and server).
- **RUN-01a** When the revision makes a part revision that a later locked revision has **superseded**, or a part marked **obsolete**, Start a run SHALL warn, naming the part, its revision and what superseded it. The run can still be started.
- **RUN-02** A run SHALL record the revision ID and content hash it was created from and SHALL render that revision's content exactly. Since locked revisions are immutable, this is the frozen snapshot.
- **RUN-03** A run SHALL have: a serial number (RUN-03a), an optional name (editable while open), creator, created time, optional **deadline** (date-time with timezone, display only, no notifications), and 0..N **assignees**.
- **RUN-03a** Runs SHALL be numbered 1, 2, 3… within their procedure, in the order the server creates them, across all revisions, and SHALL be shown as `"{Procedure} Rev {X} Run {n}"` followed by the run's name if it has one. The server assigns the number (a run started offline gets its number when it syncs), numbers are never reused or changed, and two runs created at the same moment never share one.
- **RUN-03b** *(Added v0.3.)* A run SHALL be identified like a stock item of a part (STK-09): its procedure revision's number, a space, and `RN` with its run number (RUN-03a), without leading zeros: `P00001A RN3`. Run numbers belong to the procedure, as serial and lot numbers belong to a part, so they continue across revisions (Rev B's first run may be `P00001B RN4`). A run started offline is `P00001A RN?` until it syncs. Run lists and the run page SHALL show it, and search SHALL find a run by it, by its procedure's number and `RN3`, or by `RN3` alone within a procedure.
- **RUN-04** Assignees SHALL be selectable by name or email from verified users in the run creator's org *(amended v0.3: from members of the procedure's workspace)*. **[ASSUMED]** Assignment is informational (assignees get a "Assigned to me" list) and doesn't restrict who may execute.
- **RUN-05** A run's states are **Open** and **Completed**. A run SHALL be markable **inactive** independently of state. Runs SHALL NOT be deletable. An open run marked inactive is shown as **Canceled** (menu: **Cancel run** / **Un-cancel run**) and can't be completed until un-canceled; one that uses stock is canceled as MAKE-13.
- **RUN-06** The **Complete run** action SHALL be enabled only when every node is resolved and every required verification on every completed node is satisfied. When disabled, the UI SHALL list what remains, with links to each item.
- **RUN-07** Completing a run SHALL require a confirmation dialog and SHALL then make the run permanently read-only **except comments**. A completed run SHALL NOT be re-openable.
- **RUN-08** All runs of a procedure (all revisions) SHALL be listable by anyone with view access, filterable by revision, state, assignee, issues > 0, and active/inactive.

### 8.2 Executing nodes

- **RUN-09** Multiple users SHALL be able to execute the same run simultaneously, on the same or different nodes. Changes by one user SHALL appear for others within **≤ 1 s p95** when online.
- **RUN-10** Users SHALL be able to work on nodes in any order. The UI SHALL default to a guided "next unresolved node" flow and SHALL also provide a step list for jumping anywhere.
- **RUN-11** A node SHALL be **completable** only when all its required verifications are satisfied. A step with substeps SHALL be completable only when all its substeps are resolved.
- **RUN-12** A completed or skipped node SHALL be **undoable** (returns it to unresolved; verification values stay as they were and remain editable). Undo/redo SHALL be possible any number of times, in any order, on any node, while the run is open.
- **RUN-13** **Skip** SHALL require: (1) clicking Skip, (2) entering a non-empty reason (trimmed, ≥ 1 non-whitespace char, ≤ 2,000 chars), (3) clicking Skip again to confirm. Skipping a step SHALL also skip its unresolved substeps with the same reason, each recorded as its own event.
- **RUN-14** Recording completion SHALL capture: who, when (HLC + wall-clock + device timezone), and which device/session. Each individual verification entry SHALL capture the same.

### 8.3 Verification inputs

- **RUN-15 Checkbox:** check/uncheck. Each toggle is an event.
- **RUN-16 Number:** accepts decimal input. The value SHALL be range-checked live as the user types, showing in-range or out-of-range state before completion. Out-of-range values SHALL NOT block completion. They SHALL put an **out-of-range flag** on the node. Values SHALL be stored as canonical decimal strings (not floats) to avoid rounding artifacts. Non-numeric input SHALL be rejected at the input.
- **RUN-17 Text:** free text, ≤ 10,000 characters, stored and rendered as plain text (never interpreted as HTML or Markdown). See §9 for the editing and locking model.
- **RUN-18 Image:** an **Add image** button on all platforms (file picker, multiple selection) and a **Use camera** button on mobile (native camera capture). Multiple images per image verification. Each image can be removed while the run is open (removal is an event; the image is retained in history).
- **RUN-19** *(Removed in v0.2: saving captured photos to the device photo library. A PWA can't do it silently, and prompting after every photo is too disruptive.)* **Use camera** SHALL NOT show any save or share prompt after capture, so many photos can be taken in a row.

### 8.4 Comments

- **RUN-20** Each node in a run SHALL have a comment thread. Comments are plain text (≤ 5,000 chars), timestamped, attributed, and may have image attachments **[ASSUMED]**. **Only editors can comment**; viewers see comments read-only. The server enforces this.
- **RUN-21** Editors SHALL be able to add comments while the run is open **and after completion**. **[ASSUMED]** Comments are append-only: editing creates a new version (history kept), and deletion hides the comment but keeps it in history.

### 8.5 Progress & issues

- **RUN-22** Each run SHALL show a progress bar on the run page (sticky on mobile) and in run lists, showing resolved/total nodes, with distinct segments for completed, skipped, and remaining, plus a numeric "x / y" label.
- **RUN-24** *(Added v0.3.)* A run SHALL start filed under its procedure's category (PROC-03), and an editor MAY file it under another category of the workspace, or none, at any time, completed runs included: filing is how runs are found, not part of the run's record. The Runs view SHALL filter by category (a category includes those under it, or **Not filed**). Filing a run is audited.
- **RUN-23** Each run SHALL show an **issue count** = out-of-range numbers + skipped nodes + post-sync discrepancies, with an issues panel listing each and linking to it. Issue badges SHALL appear on affected nodes. **[ASSUMED]** The count reflects the run's *current* state (e.g. a number corrected into range clears its flag), and the history still shows that it was once out of range.

---

## 9. Real-time behavior & concurrency in runs (`RT`)

- **RT-01** Run state SHALL be **event-sourced**: the server and every client derive state from an append-only event log. No event is ever modified or removed.
- **RT-02** For every input type (checkbox, number, text, image, completion, skip, undo), current value = the value from the event with the greatest HLC. All other values remain in history. **No submitted value is ever discarded.**
- **RT-03** Simultaneous image submissions to the same verification SHALL both be retained. **[ASSUMED]** Images accumulate (an image verification holds a set), so concurrent adds both appear. Removals are explicit events.
- **RT-04 Text editing lock:** when an online user focuses a text verification, they SHALL acquire an exclusive lease on it (server-granted, renewed by heartbeat, auto-expires **[ASSUMED]** 30 s after last heartbeat). Other online users SHALL see it as locked, showing who holds it, and SHALL see the text update live as it's typed (keystroke broadcast).
- **RT-05** Live keystrokes SHALL NOT each become persisted events. A text value SHALL be committed as an event on blur, after **[ASSUMED]** 2 s of typing inactivity, and at least every 10 s during continuous typing. Each commit is a history entry.
- **RT-06** Offline text edits take no lock. On sync they're resolved by RT-02 (greatest HLC wins; others go to history). The UI SHALL mark a text value that was superseded this way.
- **RT-07** Lease holders whose connection drops SHALL have their last committed text preserved. Uncommitted local text SHALL be kept in the device outbox and synced as a normal offline edit.

---

## 10. Offline & sync (`OFF`, `SYNC`)

### 10.1 Offline capability

- **OFF-01** The app SHALL be an installable PWA with a service worker that caches the app shell so it launches with no network.
- **OFF-02** The client SHALL automatically cache, with no user action, **every procedure (all revisions, including instructional images) and every run the user has opened or changed in the last 30 days**, plus the full procedure/folder listing. Cached items SHALL be kept in sync in the background while the app is on screen, and brought up to date when it comes back on screen. *(Amended v0.3: not while hidden, so a forgotten tab costs nothing.)*
- **OFF-02a** Every procedure and run SHALL have a **Keep offline forever** toggle, per user and per device. Items with it on are never evicted. A procedure kept forever also keeps all its runs.
- **OFF-02b** Items not opened or changed for 30 days and not kept forever SHALL be evicted from the device cache, but never while they have unsynced changes.
- **OFF-02c** **[ASSUMED]** The text and verification definitions (no images) of the latest locked revision of *every* procedure the user can access SHALL always be cached, since they're small. This keeps "start a run of any procedure offline" (OFF-03) working even for a procedure untouched for 30 days. Its instructional images are fetched when online.
- **OFF-02d** Settings SHALL show device storage used by the cache, with the option to clear items that aren't kept forever.
- **OFF-03** Offline, a user SHALL be able to: create runs from any active locked revision available on the device (OFF-02, OFF-02c), perform every run action (complete, undo, skip, all verification types including camera and images, comments), and complete runs. *(Amended v0.3: completing a run is online-only, MAKE-07. Everything else stays available offline.)*
- **OFF-04** Offline-created IDs SHALL be globally unique (UUIDv7) so no ID collides on sync.
- **OFF-05** The UI SHALL show connection state at all times and an **"N unsynced changes"** indicator whenever the outbox is non-empty. Tapping it SHALL list the pending items.
- **OFF-06** The app SHALL request persistent storage (`navigator.storage.persist()`) and warn if it's denied. On iOS it SHALL prompt the user to install to the Home Screen.
- **OFF-07** Images captured offline SHALL be stored locally (compressed version plus full-res if selected) and uploaded on reconnect. Upload SHALL be resumable/retried with exponential backoff.

### 10.2 Sync

- **SYNC-01** All offline actions SHALL be queued in a durable local outbox (IndexedDB) and sent automatically when connectivity returns while the app is open. On iOS, sync occurs only while the app is open (accepted risk, §19 R1). Where Background Sync is supported (Android/desktop Chromium), it SHOULD also be used.
- **SYNC-02** Sync SHALL be idempotent: retransmitted events are deduplicated by event ID.
- **SYNC-03** The server SHALL validate every synced event against current permissions and run state. Rejected events SHALL be stored and audited with a reason, never silently dropped.

### 10.3 Ordering & time

- **SYNC-04** Every event SHALL carry: a Hybrid Logical Clock timestamp, device wall-clock time (UTC epoch ms), the device's IANA timezone, and the server receive time.
- **SYNC-05** Ordering and last-write-wins SHALL use HLC. The client HLC SHALL be advanced on every message received from the server.
- **SYNC-06** If a device's wall clock differs from server time by more than **[ASSUMED]** 5 minutes when it connects, its events from that offline window SHALL be flagged "clock skew" in the history.
- **SYNC-07** All times SHALL be stored in UTC and displayed in the **viewer's** local timezone by default, with a tooltip/toggle showing the original device timezone and UTC. Exports SHALL use ISO 8601 with offset.

### 10.4 Completion vs. late-arriving offline data

Late events are compared to the run's completion event using HLC.

- **SYNC-08** Events with HLC **earlier than** the completion event SHALL be accepted and merged into the history in HLC order. They SHALL be labeled **"late-synced"** in the history, with their receive time.
- **SYNC-09** Events with HLC **later than** the completion event SHALL be stored in the run under **Post-completion submissions (not applied)**. They're fully visible and attributed, and they SHALL NOT change the run's state.
- **SYNC-10** If merging late-synced events (SYNC-08) changes the recomputed final state so that completion criteria are no longer met (e.g. a late undo un-resolves a node), the run SHALL remain completed, the affected node SHALL get a **post-sync discrepancy** issue, and the run's issue count SHALL include it. **[ASSUMED]**
- **SYNC-11** *(Amended v0.3: runs can no longer be completed offline (MAKE-07), so this applies only to runs completed before v0.3.)* If two devices complete the same run offline, the completion with the lowest HLC SHALL be the run's completion, and the other SHALL be recorded as a post-completion submission.

---

## 11. Images & storage (`IMG`)

- **IMG-01** All images (run verifications, comments, instructional images) SHALL be compressed **on the client** before upload by default: longest edge ≤ **3072 px**, **JPEG** at quality ≈ 0.85, target ≈ 0.5–1.5 MB. JPEG is used because it carries embedded metadata reliably across all browsers and viewers (IMG-05). Images already under these limits SHALL NOT be re-encoded.
- **IMG-02** The user SHALL be able to tick **Keep full-resolution** per image. The original file is then uploaded in addition to the compressed version.
- **IMG-03** Full-resolution originals SHALL be limited to **50 MB** each. Larger files SHALL be rejected with a clear message (the compressed version may still be attached). Only image MIME types SHALL be accepted (JPEG, PNG, WebP, HEIC/HEIF, AVIF). Raw formats SHALL be rejected.
- **IMG-04** HEIC input SHALL be converted to JPEG for the compressed version.
- **IMG-05** **No metadata SHALL be stripped from any image.** Full-res originals are stored byte-for-byte. For compressed versions, the original's metadata blocks (EXIF including GPS, XMP, ICC profile, and maker notes) SHALL be copied verbatim into the compressed JPEG. Only the pixel-dimension fields may differ. Pixels SHALL stay in the original's sensor orientation so the copied EXIF Orientation tag remains correct, and display SHALL honor that tag.
- **IMG-05a** On upload the client SHALL also extract the metadata to JSON, stored server-side with the image record, so it survives even if a file is later re-encoded. The UI SHALL show an image's metadata (capture time, camera, GPS location) in its detail view.
- **IMG-05b** Because GPS is kept, anyone with view access to a run can see where its photos were taken. This is accepted (§19 R4) and SHALL be noted in the share dialog.
- **IMG-06** Every stored image SHALL be content-addressed (SHA-256) and immutable. Replacing an image adds a new image; the old one remains in history.
- **IMG-07** Images SHALL only be served to users with view access to the containing procedure/run (authorized via the Worker; no public bucket URLs).
- **IMG-08** The app SHALL display a storage meter (used / free-tier cap) to all users. At **90%** it SHALL warn. At **98%** new uploads SHALL be blocked and the app goes read-only for uploads with a banner, while all other functions keep working. Offline-captured images SHALL be kept in the device outbox until space is available, never discarded.
- **IMG-09** Capacity target: **5,000 images** (compressed) within the free tier, with headroom for some full-res originals (see §15 budget).
- **IMG-10** Thumbnails SHALL be generated client-side at upload (≤ 400 px) and stored, so lists and timelines don't load full images.

---

## 12. History & audit (`HIST`, `AUD`)

- **HIST-01** Every run event SHALL be viewable in a **run history** timeline (filterable by node, user, type) and in a per-node history drawer, showing old → new values, images, user, times (SYNC-04), and labels (late-synced, clock skew, superseded, post-completion, rejected).
- **HIST-02** History SHALL be immutable from every interface. There SHALL be no API to edit or delete events.
- **HIST-03** Each run's event log SHALL be hash-chained (each event includes the hash of the previous event in server order). The UI SHALL show a "history verified" indicator, and export SHALL include the chain head hash. *(Gives tamper evidence for records.)*
- **AUD-01** A global audit log SHALL record: sign-ins, first sign-in (account creation), refused sign-ups (AUTH-09), org and admin changes (ORG-05), sharing/permission changes, folder moves, procedure/revision create/lock/inactive/reactivate, run create/complete/inactive/assign, exports, imports, rejected sync events, and storage-cap state changes. *(Extended in v0.3 by TRC-08.)*
- **AUD-02** Each procedure SHALL have an **Activity** view showing audit entries scoped to it (all revisions and runs), visible to viewers.
- **AUD-03** Audit entries SHALL be append-only and retained indefinitely.

---

## 13. Export & import (`EXP`)

- **EXP-01** Any viewer SHALL be able to export a **revision** to Markdown in the format in Appendix A.
- **EXP-02** Any viewer SHALL be able to export a **run** to Markdown: header (procedure, rev, hash, run name, creator, created, deadline, assignees, state, completed by/at, issue count), each node with its instructions, final values, who/when per verification, flags, skip reasons, comments, and an appendix with the full event history and post-completion submissions.
- **EXP-03** Exports SHALL be downloadable as a single `.md` (images referenced by authenticated app URLs) or a `.zip` bundle containing the `.md` and an `images/` folder with relative links. **[ASSUMED]** The zip is the default.
- **EXP-04** Users SHALL be able to import a procedure exported by this app (`.md` or `.zip`) as a **new procedure** (Rev A draft) in a location they can edit. Import of run exports SHALL be rejected with a clear message.
- **EXP-05** Export → import → export of a revision SHALL produce semantically identical Markdown (round-trip fidelity), except for IDs and dates.
- **EXP-06** Import SHALL validate the format version and report line-numbered errors for malformed input without creating partial procedures.
- **EXP-07** Any viewer SHALL be able to export a revision (a draft as it currently is) as a printable PDF checklist, through the browser's print: every step and substep with a Done box, checkbox verifications as boxes, number verifications as write-in boxes with their unit and limits, text verifications as lines to write on, and photo verifications as "Take a picture" with a box. It SHALL print black on white in either app theme, on A4 or US Letter. Each step and each substep SHALL be kept on one page: one that doesn't fit in the space left starts the next page, and only that one moves.

---

## 14. UI, mobile & accessibility (`UI`)

- **UI-01** Every feature in this document SHALL be fully usable on phones (≥ 360 px wide) and desktop. There is no feature that requires desktop.
- **UI-02** Touch targets SHALL be ≥ 44×44 px. The run page SHALL be operable one-handed (primary actions reachable at the bottom on mobile). *(Amended 2026-12-18:)* the bar's Previous, Steps and Next buttons SHALL keep their place whatever the step's own actions are (Skip and Complete, Undo, Complete run or none), so a step completed by someone else doesn't move them under a tap.
- **UI-03** The run page SHALL keep the progress bar, sync state, and the current node's primary action visible while scrolling on mobile.
- **UI-04** Light and dark modes SHALL be supported, following the system setting with a manual override.
- **UI-05** The app SHALL meet WCAG 2.1 AA for contrast, keyboard operability on desktop, and screen-reader labels on all controls.
- **UI-06** Destructive or irreversible actions (lock revision, skip, complete run, mark inactive) SHALL always require explicit confirmation, as specified per feature.
- **UI-07** Lists SHALL support search by title across procedures the user can access, with inactive items excluded unless "Show inactive" is on. *(Amended v0.3: a workspace's Procedures and Runs lists each have their own search box, as Parts and Stock do; runs are found by serial or name. Every list's toolbar is the same: search, Filters, Sort; "Show inactive" is in the page's ⋯ menu.)*
- **UI-08** The procedure lists (a workspace's Procedures, a folder, Shared with me) and the run lists (the Runs page, a procedure's runs) SHALL offer a **sort order**. Procedures: recently edited by me (the default; what I edited most recently first, then the rest by their last edit by anyone), recently edited by anyone, newest, oldest, name A–Z, name Z–A; folders stay first, by name. Runs: recently worked on by me (the default; anything I recorded in a run counts), recently changed by anyone, deadline soonest (open runs first), newest, oldest, and by serial (procedure, revision, run number). Creating, renaming, describing, moving, locking or (de)activating a procedure or revision and editing its draft count as editing it. Names compare naturally (`Test 9` before `Test 10`). A procedure list's order is kept in the URL; the Runs page remembers its order on the device with its filters.
- **UI-09** A workspace's Home SHALL list what I **edited, opened or worked on lately** there, the same on every device: procedures (edited or opened), runs, parts and stock items (not voided parts or used-up and scrapped items), newest first, each marked with its kind and when, with the workspace tabs' icon for its kind, opening its page. Opening a procedure or one of its revisions SHALL be recorded on the server; offline, the procedures this device opened stand in. Only my own edits and opens count, and only members see the list.

---

## 15. Platform, architecture & free-tier budget (`PLAT`)

### 15.1 Stack

| Layer | Choice |
|---|---|
| Backend | **Rust** on Cloudflare Workers (`worker` crate, compiled to WebAssembly) |
| Real-time + per-document state | **Durable Objects** (SQLite-backed, WebSocket Hibernation API): one DO per draft (Yjs/`yrs` doc), one DO per run (event log, leases, broadcast) |
| Global index | **D1**: users, orgs, grants, folders, procedure/revision/run metadata, audit log, search |
| Images & exports | **R2** (private bucket, served through the Worker) |
| Frontend | TypeScript PWA (**[ASSUMED]** SolidJS or Svelte, static build), served by Workers Static Assets on the custom domain |
| Client storage | IndexedDB (outbox, cache), Cache Storage (shell, images) |
| CRDT | Yjs (client) ↔ `yrs` (server) |

- **PLAT-01** The whole system SHALL run on the Cloudflare **Workers Free** plan with no paid add-ons.
- **PLAT-02** The app SHALL be served on Cooper's custom domain (DNS on Cloudflare) over HTTPS only, with HSTS.
- **PLAT-03** Heavy compute (image compression, HEIC conversion, thumbnailing, Markdown rendering, hashing images) SHALL run on the client. The server does validation, ordering, storage, and broadcast only, to stay within per-request CPU limits.
- **PLAT-04** The deployed Worker bundle SHALL fit within the free-plan compressed size limit (verify at build; see §15.2).
- **PLAT-05** The build SHALL include a quota-usage dashboard (admin page) showing daily requests, DO rows written, D1 rows written, and R2 storage against free limits.

### 15.2 Free-tier limits (verify at deploy)

| Resource | Free limit (as researched 2026-10-21) | Design impact |
|---|---|---|
| Workers requests | 100,000 / day | Fine for team scale. Static assets don't count against it. |
| Workers CPU | Small per-invocation budget (tens of ms) | PLAT-03 |
| Worker size | ~1–3 MB compressed (sources disagree) | Keep Rust wasm lean; verify in CI |
| DO requests | 100,000 / day; incoming WS messages billed 20:1 | Keystroke broadcast is cheap; hibernate idle sockets |
| DO duration | 13,000 GB-s / day | Hibernation API required |
| DO SQLite rows written | 100,000 / day | Keystrokes are NOT persisted (RT-05); commit batching |
| DO storage | 5 GB total | Event logs are small; images live in R2 |
| D1 | 5 GB; 5 M rows read / day; 100 k rows written / day | Index only |
| R2 | 10 GB; 1 M Class A, 10 M Class B ops / month; no egress fees | Primary image constraint |

### 15.3 Storage budget (5,000-image target)

- 5,000 compressed images × ~1 MB avg ≈ **5 GB**
- 5,000 thumbnails × ~40 KB ≈ **0.2 GB**
- Instructional images (assume 1,000 × 1 MB) ≈ **1 GB**
- Headroom for full-res originals ≈ **3.5 GB** (≈ 70 × 50 MB worst case, or ≈ 700 × 5 MB typical phone originals)

Total ≈ 10 GB → IMG-08 thresholds protect the cap. Above this, R2 costs about $0.015/GB-month (a paid upgrade, out of scope).

---

## 16. Security & input handling (`SEC`)

- **SEC-01** All user-supplied text (titles, instructions, text verifications, comments, skip reasons, names) SHALL be length-limited **on the server** (limits in this spec), validated as UTF-8, and normalized (NFC). Oversized or invalid requests SHALL be rejected with 4xx without partial writes.
- **SEC-02** Every message and request body SHALL have a hard size cap enforced before parsing (**[ASSUMED]** 256 KB for JSON/WS messages; images go to R2 via size-checked upload). Parsing SHALL use bounds-checked Rust deserialization with no `unsafe` in request-handling code. *(This is the "don't get Heartbled" requirement: no trusting client-supplied lengths, no over-reads, no unbounded allocations.)*
- **SEC-03** Plain-text fields SHALL always be rendered as text nodes (never `innerHTML`). Markdown SHALL be rendered through the sanitizer in EDIT-06. A strict Content-Security-Policy SHALL forbid inline scripts and third-party script origins.
- **SEC-04** Every API call and WebSocket message SHALL be authorized server-side against D1 grants. The client is never trusted for permissions, lock state, revision immutability, or run completion state.
- **SEC-05** State-changing HTTP endpoints SHALL be protected against CSRF (SameSite cookies + Origin check). WebSocket upgrades SHALL check Origin.
- **SEC-06** Rate limits SHALL apply to sign-in attempts, uploads per user, and share invitations per user.
- **SEC-10** The admin page and its API SHALL be reachable only by admins, checked server-side.
- **SEC-07** Uploaded images SHALL be served with `Content-Type` from a server-side allowlist, `X-Content-Type-Options: nosniff`, and `Content-Disposition` appropriate to type. SVG uploads SHALL be rejected.
- **SEC-08** Dependencies SHALL be audited in CI (`cargo audit`, `npm audit`). The build SHALL fail on known critical vulnerabilities.
- **SEC-09** Fuzz tests SHALL cover the Markdown import parser and the event/message decoder.

---

## 17. Non-functional requirements (`NFR`)

- **NFR-01** Real-time propagation ≤ 1 s p95 (EDIT-13, RUN-09) for up to 10 concurrent editors per document.
- **NFR-02** Run page interactive within 2 s on a mid-range phone on 4G, and within 1 s offline from cache.
- **NFR-03** No data loss: in a chaos test (§18, T-SYNC), 0 of N submitted events or images may be missing after sync.
- **NFR-04** Browser support: current and previous major versions of Safari (iOS + macOS), Chrome (Android + desktop), Firefox, Edge.
- **NFR-05** The codebase SHALL have automated tests for every SHALL that can be automated, run in CI on every push.
- **NFR-06** *(Added v0.3.)* A page opened before on this device SHALL show at once from what the device saved last time, while its data is still asked for; if the server's answer differs, the page SHALL update to it without asking again. Inventory (online-only, STK-15) is saved only for this: never shown offline, never refreshed in the background, and dropped after 7 days unused. A field being typed in is not replaced when the page updates.
- **NFR-07** *(Added v0.3.)* Reads a page asks for together SHALL go to the server as one request (at most 12 paths), each answered exactly as if asked alone, with the same sign-in and permission checks; only API reads that answer JSON can be batched (not photos, live connections or batches). If the batch fails, each read is asked for alone.

---

## 18. Compliance matrix

Method: **A** = automated test (unit/integration/E2E in CI), **M** = manual test script on real devices (iPhone Safari PWA, Android Chrome PWA, desktop browser), **I** = inspection/code review.

### 18.1 Part I — Procedures

| ID | Acceptance test | Method |
|---|---|---|
| AUTH-01 | Sign in with Google from desktop and both mobile PWAs; land in My Procedures; no password or sign-up form exists anywhere | A+M |
| AUTH-04 | Google token with `email_verified=false` is refused; user keyed by `sub` | A |
| AUTH-06 | Cookie flags present; offline actions taken under an expired session sync after re-login | A |
| AUTH-07 | Rename display name; email updates from Google on next sign-in | A |
| AUTH-08 | Sign out with 3 pending events shows a warning with "3" | A |
| AUTH-09 | With an allowlist set: unlisted new account refused (no user or session row, audited); listed email, listed domain, initial admin and emailed invitee get in; existing account still gets in after being unlisted | A |
| ORG-01 | Domains match exactly: `x.umd.edu` is NOT in UMD unless listed; a domain can't be added to two orgs | A |
| ORG-02 | Fresh deploy contains only the UMD org with `umd.edu` + `terpmail.umd.edu`; users on both domains are in it | A |
| ORG-03 | Two gmail.com users share no org; "share with org" and assignment unavailable to them; individual sharing works | A |
| ORG-04 | Admin adds a domain → that domain's users join on next request and org grants apply; removing it revokes them | A |
| ORG-05 | Admin creates org, edits domains, grants admin; each action audited; initial admins set from `INITIAL_ADMIN_EMAILS` | A |
| ORG-06 | Admin with no shares can't open a private procedure | A |
| SHR-01 | Folder grant gives access to nested procedures; highest role wins across paths | A |
| SHR-02 | Each share mode grants exactly the stated access; "everyone" is view-only for a signed-in stranger | A |
| SHR-03 | Share to an email with no account; first Google sign-in with it → access appears | A |
| SHR-04 | Each URL type opens the right page; no-access URL shows request page without the title | A |
| SHR-05 | Item in My Procedures invisible to another user's lists, search, and direct URL | A |
| SHR-06 | Create nested folders, move procedure, share folder | A+M |
| SHR-07 | Shared item appears in Shared with me | A |
| SHR-08 | Revoke while target is offline; their cache purges on sync; their offline events are rejected and audited | A |
| SHR-09 | Each sharing change appears in the audit log | A |
| PROC-01 | Create procedure → Rev A draft exists | A |
| PROC-02 | Inactive procedure hidden by default, visible with filter and by URL; reactivate works | A |
| REV-01 | Second draft creation is refused while one exists | A |
| REV-02 | "New revision" disabled/refused while latest is a draft; after lock, new draft copies content | A |
| REV-03 | Letters A→Z→AA; inactive draft keeps its letter | A |
| REV-04 | Lock dialog shows "THIS CANNOT BE UNDONE", appears on every lock, and cancel leaves the draft unlocked | A+M |
| REV-05 | Direct API/WS edits to a locked revision are rejected | A |
| REV-06 | Hash is stable across re-serialization; run stores it | A |
| REV-07 | Rev B runnable after Rev C locked; "Superseded" label shown | A |
| REV-08 | No delete endpoint exists; inactive works for drafts and locked revs | A+I |
| REV-09 | Run creation from an inactive revision refused | A |
| EDIT-01..04 | Build a 2-level structure; 3rd level impossible; reorder by drag on desktop and phone; numbering correct; invalid demote blocked | A+M |
| EDIT-05..06 | Rendering fixture: GFM tables render; `<script>`, `<img onerror>`, `javascript:` links are neutralized | A |
| EDIT-07 | Paste image into instructions → compressed, stored, renders, zoomable on phone | A+M |
| EDIT-08 | Create the 12-image/3-number/1-text/1-checkbox node; survives save, lock, export, import | A |
| EDIT-09 | New verification defaults to required | A |
| EDIT-10 | Min > max rejected; unit/target saved | A |
| EDIT-11..12 | Image verification satisfied by ≥1 image; zero-verification node completes with one click | A |
| EDIT-13 | Two clients type in the same instruction; each sees the other's characters ≤ 1 s p95 | A |
| EDIT-14 | Concurrent edits to the same paragraph merge without loss (CRDT property test) | A |
| EDIT-15 | Presence shows both users and their nodes | M |
| EDIT-16 | Offline: draft read-only with banner; locked revision fully readable | A+M |
| EDIT-17 | Snapshots listed; restore creates a new edit | A |
| EDIT-18 | Import 2 steps + 1 substep from another procedure, including images and verifications | A |
| EDIT-19 | Copy steps across tabs and procedures; paste into a text editor yields Markdown | A+M |
| EDIT-20 | Substep→step conversion on paste; invalid paste rejected | A |
| EDIT-21 | Preview a draft as a run: a required checkbox blocks Complete until checked; after leaving, no run exists | A |
| EDIT-22 | A comment in a Rev A run shows under the same step in the Rev B draft; edits show, hidden comments don't; runs from before the comment index are copied in on first view; viewers can read, others can't | A |
| RUN-01 | Create run from locked rev online and offline; draft run creation refused by server | A |
| RUN-02 | Run renders the exact locked content; stored hash matches | A |
| RUN-03 | Name/deadline/assignees saved; deadline shown with timezone; no notification sent | A |
| RUN-03a | Runs numbered 1..n per procedure across revisions; concurrent creates get distinct numbers; retried create keeps its number; numbers immutable | A |
| RUN-04 | Assignee picker shows only verified same-org users; "Assigned to me" lists it | A |
| RUN-05 | No delete endpoint; inactive toggles | A+I |
| RUN-06 | Complete-run disabled with an accurate remaining list until everything is resolved | A |
| RUN-07 | After completion: all inputs refused (UI + server) except comments; no reopen path | A |
| RUN-08 | Run list filters work; viewer sees all runs | A |
| RUN-09 | Two users complete different nodes, and the same node, concurrently; both see updates ≤ 1 s p95 | A |
| RUN-10 | Guided next-node flow plus jump-anywhere list | M |
| RUN-11 | Completion refused with an unsatisfied required verification or unresolved substep; optional ones don't block | A |
| RUN-12 | Complete → undo → redo ×5 on random nodes in random order; state and history correct | A |
| RUN-13 | Skip without reason impossible; two-click confirm; skipping a step skips its substeps | A+M |
| RUN-14 | Every completion and verification event shows user, HLC, wall time, timezone, device | A |
| RUN-15..17 | Checkbox toggles logged; number accepts `12.50`, rejects `abc`, flags out-of-range live, stores `"12.50"`; text 10,000-char limit enforced | A |
| RUN-18 | Add image (multi-select) on desktop/phone; Use camera on iPhone and Android; remove keeps history | M |
| RUN-19 | Take 10 photos in a row with Use camera on iPhone and Android; no prompt appears between shots | M |
| RUN-20..21 | Editor comments (with image) on an open and a completed run; edit and hide keep history; viewer has no comment box and server rejects a viewer comment | A |
| RUN-22 | Progress bar segments match counts; sticky on mobile | A+M |
| RUN-23 | Issue count = out-of-range + skipped + discrepancies; panel links work | A |
| RT-01..02 | Property test: random concurrent event streams converge to the same state on all clients and server; no value missing from history | A |
| RT-03 | Two simultaneous image adds → both present | A |
| RT-04 | User A focuses text → B sees lock + live text; lease expires 30 s after A's tab is killed | A |
| RT-05 | Typing 500 chars produces ≤ N commit events (not 500); final text committed on blur | A |
| RT-06 | Two offline text edits → greatest HLC is current, other in history marked superseded | A |
| RT-07 | Kill connection mid-typing; uncommitted text syncs later | A |
| OFF-01 | Airplane mode cold start of installed PWA loads app | M |
| OFF-02 | Open a procedure and a run, go offline: both fully available, including images, with no user action | A+M |
| OFF-02a | Keep-forever item survives a simulated 31-day clock advance; its runs are cached too | A |
| OFF-02b | Untouched item evicted after 30 days; item with unsynced changes not evicted | A |
| OFF-02c | Offline: start a run of a procedure never opened on this device | A |
| OFF-02d | Settings shows cache size; clear keeps kept-forever items | A |
| OFF-03 | Offline: create run, do every action type, complete it; reconnect → server matches device | A+M |
| OFF-04 | IDs are UUIDv7; collision test over 10⁶ generated IDs | A |
| OFF-05 | Offline indicator + accurate unsynced count; list of pending items | A+M |
| OFF-06 | Persistent storage requested; iOS install prompt shown in Safari | M |
| OFF-07 | 20 offline photos upload on reconnect; interrupted upload resumes | A+M |
| SYNC-01 | Outbox survives app kill and device reboot | M |
| SYNC-02 | Replaying the same batch twice yields no duplicates | A |
| SYNC-03 | Event from revoked user / to locked revision is stored as rejected + audited | A |
| SYNC-04..05 | Every event has HLC, wall time, tz, receive time; HLC monotonic across reconnects | A |
| SYNC-06 | Device clock set +1 h → events flagged clock skew | A+M |
| SYNC-07 | Viewer in another tz sees local times; tooltip shows device tz; export uses ISO 8601 offsets | A |
| SYNC-08 | Offline edits made before another user completes the run → merged, labeled late-synced | A |
| SYNC-09 | Offline edits made after completion → shown under post-completion, state unchanged | A |
| SYNC-10 | Late undo before completion → run stays completed, discrepancy issue added | A |
| SYNC-11 | Two offline completions → lowest HLC wins, other recorded | A |
| IMG-01 | 12 MP photo → JPEG ≤ 3072 px, ~0.5–1.5 MB; small image not re-encoded | A |
| IMG-02..03 | Full-res kept when ticked; 51 MB and raw files rejected with a message | A |
| IMG-04 | HEIC from iPhone converts | M |
| IMG-05 | Fixture photos (iPhone HEIC, Android JPEG, rotated): `exiftool` diff of original vs. compressed shows only dimension fields changed, GPS/XMP/ICC/maker notes present; displays upright; full-res is byte-identical | A |
| IMG-05a | Metadata JSON stored and shown in image detail view | A |
| IMG-05b | Share dialog shows the location notice | A |
| IMG-06 | Re-upload of the same bytes dedupes; replace keeps old in history | A |
| IMG-07 | Unauthorized image URL request → 403/404 | A |
| IMG-08 | Simulated 90% → warning; 98% → uploads blocked, outbox retains images, rest works | A |
| IMG-09 | Load test with 5,000 images: lists/thumbnails performant, storage within budget | A |
| IMG-10 | Thumbnails ≤ 400 px used in lists | A |
| HIST-01 | Timeline and node drawer show all labels and filters | A+M |
| HIST-02 | No edit/delete endpoints for events (route inventory) | A+I |
| HIST-03 | Tampering with a stored event breaks the chain indicator | A |
| AUD-01..03 | Each listed action produces an audit entry; no delete path | A+I |
| EXP-01..02 | Revision and run exports match Appendix A; run export includes history and post-completion data | A |
| EXP-03 | .md and .zip both download; zip links resolve offline | A |
| EXP-04 | Import .md and .zip as new Rev A draft; run export import refused | A |
| EXP-05 | Round-trip test on a fixture covering every feature | A |
| EXP-07 | Printable checklist shows every step with Done, each verification in its printed form, and nothing else of the app | A |
| EXP-06 | Malformed file → line-numbered errors, nothing created | A |
| UI-01..03 | Full E2E suite run at 360 px and 1440 px widths; sticky elements present | A+M |
| UI-04 | Light/dark/system | M |
| UI-05 | Automated axe scan with zero AA violations + keyboard walk-through | A+M |
| UI-06 | Each irreversible action requires confirmation | A |
| UI-07 | Search finds by title, honors inactive filter and permissions | A |
| UI-08 | Procedure and run lists sort by each order, by default what I edited or worked on last; draft editing and comments count | A |
| UI-09 | Recent lists my own procedures (edited and opened), runs, parts and items, newest first, this workspace only, members only (integration); Home shows and opens them, opening a procedure is recorded (E2E) | A |
| PLAT-01..02 | Deployed on Workers Free, custom domain, HTTPS + HSTS | I |
| PLAT-03 | Server CPU per request p99 under the free limit in load test | A |
| PLAT-04 | CI fails if wasm bundle exceeds the limit | A |
| PLAT-05 | Quota dashboard shows live numbers | M |
| SEC-01..02 | Oversized/invalid UTF-8/oversized-frame inputs rejected with 4xx and no partial write; `#![forbid(unsafe_code)]` in handler crates | A+I |
| SEC-03 | XSS fixture suite in every text field; CSP header present | A |
| SEC-04 | Authorization test matrix: every endpoint × every role | A |
| SEC-05 | Cross-origin POST and WS upgrade rejected | A |
| SEC-06 | Sign-in, upload and invite floods throttled | A |
| SEC-10 | Non-admin gets 403 on every admin endpoint | A |
| SEC-07 | Served image headers correct; SVG rejected | A |
| SEC-08 | CI audit step present and blocking | I |
| SEC-09 | Fuzz targets run ≥ 10 min in CI nightly, zero crashes | A |
| NFR-01..02 | Measured in load/perf test | A |
| NFR-03 | Chaos test: 3 devices, random disconnects, 1,000 events + 50 images → 0 lost | A |
| NFR-04 | E2E suite across browser matrix | A |
| NFR-05 | Coverage report maps tests to requirement IDs | I |
| NFR-06 | Unit: a load window shows the saved copy, reloads when the server differs, reuses the answers; inventory saved only for display | A |
| NFR-07 | Integration: a batch answers each path as alone, per caller; only API reads, at most 12, same-origin | A |

### 18.2 Part II — Inventory

| ID | Acceptance test | Method |
|---|---|---|
| WS-01 | Every procedure, folder, part, location and stock item has exactly one workspace (schema constraint + API) | A+I |
| WS-02 | Create workspace → creator is Admin | A |
| WS-03 | First sign-in makes no personal workspace; asking makes exactly one; adding a member to it or archiving it is refused | A |
| WS-04 | Role matrix: every workspace endpoint × Admin/Editor/Viewer/non-member; item grant + workspace role → highest wins | A |
| WS-05 | Add by email (pending until first sign-in); change role; remove; last admin can't leave/be removed/demoted | A |
| WS-06 | Link joins instantly; Admin link refused at creation; expired, used-up, revoked and wrong-domain links refused; allowlist still applies | A |
| WS-07 | Only an admin can grant admin, only to a member | A |
| WS-08 | Removed member's next request is refused | A |
| WS-09 | Archive → read-only, hidden; unarchive works; no delete endpoint | A+I |
| WS-10 | Procedure referencing a part can't move workspace; one without can, by a two-workspace editor | A |
| WS-11 | Outsider with an item grant opens the procedure, sees part names/IPNs, gets 403/404 on the part; no "share with org" control | A |
| WS-12 | System admin sees workspace list and counts; 403/404 on contents | A |
| WS-13 | Each membership/role/link/archive change audited | A |
| PART-01..04 | Create designed and catalog parts with every field; mix flag; mix has no Add stock and never appears in stock lists | A |
| PART-05 | Suggestions per rule; override works; tracking change refused once stock exists | A |
| PART-06 | Parameters CRUD; category template prompts; required templates refuse a missing or cleared value, older parts show it missing; search/filter by parameter | A |
| PART-07..12 | IPN shown first everywhere; MPN + alternates; supplier listing with pack size in another unit; revision-specific listing; USD stored with currency; estimated price derivation and override | A |
| PART-13..14 | One draft at a time; new revision copies latest locked; confirmation dialog; inactive draft | A+M |
| PART-15..16 | Lock dialog as REV-04; frozen fields refused by API after lock; editable fields still editable with history; no unlock endpoint | A+I |
| PART-17 | Lock B → A shows "Superseded by Rev B" in BOMs, procedures, stock | A |
| PART-18 | Lock refused for each missing condition, with the reason | A |
| PART-19..21 | Obsolete hides from pickers and is reversible; void needs admin + typed IPN + reason, lists dependents, badges them, number never reused; no delete endpoint | A+I |
| PART-22 | Read-only until Edit mode; two clients see each other's field edits ≤ 1 s p95; field lease and commits as RT-04/05 | A+M |
| PART-23 | Every committed change has a history event; no edit/delete path | A+I |
| PART-24 | Copy gets a new number and a "copied from" link | A |
| IPN-01..02 | Generated IPNs match `S00012A`, category beside them; one counter across kinds; width fixed at creation; exhaustion refuses creation; old-format parts renumbered once with former IPNs kept | A |
| IPN-03 | All past IPNs listed; search finds by each and by bare number | A |
| IPN-04 | No year control in part creation; admin-only year change | A |
| IPN-05..06 | Fixed width per level enforced; sibling uniqueness; leaves only; codes and names always editable; a used category can't be removed or gain children | A |
| IPN-07 | New year copies the tree; old tree read-only; its parts keep showing its codes until moved | A |
| IPN-08..09 | A revision keeps the number and category; Change category keeps the number, is in the history, and offers new labels | A+M |
| IPN-10..11 | Cascading dropdowns show only children; live IPN preview; editor shows prefixes, next IPN and parts | A+M |
| IPN-12 | Decoder diagram generated per year, matches the tree | A |
| IPN-13 | Property test: generate → decode round trip over random trees | A |
| UNIT-01..07 | Every listed unit converts to canonical; missing factor refused; liquids shown by mass; partial use keeps the same item; imperial-in-brackets setting | A |
| STK-01 | Location tree; inactive refused while holding stock; no delete endpoint | A |
| STK-02..04 | Fields stored; serial qty 1; lot per location; untracked merges; status wording "Used up in" vs "Installed in" | A |
| STK-05..06 | Every operation works; every operation that would go negative is refused with the shortfall, including concurrent ones | A |
| STK-07 | Damaged/installed/consumed stock not available; expired flagged but available | A |
| STK-08 | Add 3 packs of a 200 g listing for $45 → 600 g at $0.075/g | A |
| STK-09 | SN/L/B sequences per part without leading zeros, continuing after zero-padded ones; revision B continues A's serials; note shown | A |
| STK-10 | Install/uninstall; contents tree; history | A |
| STK-11..12 | Every op in the ledger; tampering breaks the chain indicator; history filters | A |
| STK-13 | Two clients see stock changes ≤ 1 s p95 | A |
| STK-14 | Low-stock list; projection on a fixture usage series; "not enough history" below 3 uses | A |
| STK-16 | Runout from uses and stocktakes (less, more, same; under a day; quiet stretch); one row per revision with totals, filters, qty sort; opening a row | A |
| STK-18 | Change a stock item to another locked revision: warning, reason, history; refused for drafts, same revision, no reason | A+I |
| STK-15 | Offline: stock/part writes unavailable; cached procedure shows part names/IPNs | A+M |
| BOM-01..03 | Lines with pinned revisions, ref des, substitutes, 500 cap; flags for superseded/obsolete/void; bump one/all; cycles and depth > 16 refused | A |
| BOM-04 | Mix recipe scales into a parent | A |
| BOM-05 | Cost and mass roll-up over 3 levels; missing data flagged | A |
| BOM-06 | Build check counts and shortfalls on a fixture | A |
| BOM-07 | CSV flat/indented match fixtures | A |
| BOM-08 | KiCad fixture: matches by MPN, creates missing parts, groups ref des | A |
| BOM-09 | Fixture BOM: make/buy/stock rows, forward dates, longest chain; part page chart | A |
| BOM-10 | Serial line fitted or used up; procedure's own choice; completion installs or consumes accordingly; a part a run fitted can be marked used up in that run | A |
| BOM-11 | Split lines: rules, share roll-ups, one child per run for all parts split from it, build check, where-used, sibling note | A |
| MAKE-01..03 | Outputs/process materials/install/uninstall declared; inputs derived (mix expanded); lock needs locked part revisions; superseded flag; prompt on part lock | A |
| MAKE-04..05 | Part verification picks/scans an item (offline scan resolved at completion); linked number sets consumed quantity | A |
| MAKE-06 | Shortfall warning at run start doesn't block | A |
| MAKE-07 | Completion refused offline; pick panel pre-fill order; scrap counted as an issue | A |
| MAKE-08 | Short input → completion refused, nothing posted; injected failure between DOs → exactly one posting after retry | A |
| MAKE-09..10 | Batch record created and linked; outputs link to run and procedure revision | A |
| MAKE-11 | Build time stored per procedure revision | A |
| MAKE-07a | Made good + scrapped re-plans what's used; over plan refused unless confirmed | A+I |
| MAKE-12 | Take at start: labeled pieces and offcut; replay is the same take; completion asks only for the rest; refused after completion | A+I |
| MAKE-13 | Cancel gives stock back (or scraps it) once; bare inactive refused; canceled can't take or complete; un-cancel needs stock again | A+I |
| MAKE-14 | Draft procedure lists parts with newer revisions; Bump all to latest moves every line | A |
| LBL-01 | QR opens the record; still opens after re-filing | A |
| LBL-02 | Label SVG/PNG/PDF/QR-only/.txt for each target size; multi-label sheet | A |
| LBL-03 | STL/3MF text label is valid (slicer import) at the stated size and thickness | A+M |
| LBL-04 | Scanner works in iOS Safari and Android Chrome; scan-to-move moves the item | M |
| LBL-05 | Search finds by name, each IPN, bare number, MPN, SKU, parameter, honoring permissions | A |
| LBL-06 | P21 job bytes and bitmap (unit), one-click print with a stand-in port, busy and out-of-labels handling (E2E); printed on a real P21 | A+M |
| LBL-07 | Labels printed during a run: one per reserved serial or lot; QR opens the run, then the item it made; scanned as an input, it matches that item | A |
| RAW-16 | Similar materials: other names, grades and typos found shape for shape, other grades never, liquids against liquids and filament against filament, voided ones left out; the dialog lists them with Go back and Create anyway | A |
| RAW-17 | Filament: created beside Liquid, weighed in grams, entered in spools (own grams per spool) and by length with its g/m, form fixed; untracked by default and merging at a place; flight-critical lot per spool; old lot-tracked filament merged once | A |
| RAW-18 | Tare: a container's empty weight from its material's default, changeable; a count by scale weight takes it off, refused without one or below it; liquids a lot per container | A |
| RAW-01..11 | Fit and yield for every shape (exact plate thickness and tube wall, turned blocks, L-shaped outlines, kerf); cut leaves the right rest, splits an offcut with the next piece number, keeps price by volume; BOM blanks in build check, enough-for and the pick panel; the cut drawing on desktop and phone | A |
| TRC-01..04 | Where-used (with enough-for, a mix's per unit), genealogy and reverse trace on a 3-level fixture with a mix; history export | A |
| TRC-05 | CSV exports match fixtures | A |
| TRC-06 | Import: row-numbered errors and nothing created on a bad row; KiCad and InvenTree fixtures import | A |
| TRC-07 | Bundle export → import elsewhere: new numbers, category prompts, MPN reuse, source recorded | A |
| TRC-08 | Each listed action audited | A |
| INV-01..02 | Concurrent writes serialized; completion posting idempotent under retry | A |
| INV-03 | Inventory rules covered by `procedures-core` tests | I |
| INV-04 | Load test at the stated volumes stays within §15 | A |
| INV-05 | Each limit enforced on the server | A |
| INV-06 | Parts, stock and location lists sort by each order, by default what I edited last; Back steps up one category at a time; names, places and serials compare naturally; low stock furthest below first | A, I |

---

## 19. Open questions, assumptions & risks

### 19.1 Decisions closed in v0.2 (2026-10-22)

1. Google sign-in only; no email/password, no outbound email (AUTH).
2. Viewers cannot comment (§5.1, RUN-20).
3. Orgs are admin-created with exact domain lists; seeded with UMD only (`umd.edu`, `terpmail.umd.edu`); consumer domains form no org (ORG).
4. No photo-library backup and no post-capture prompts (RUN-19).
5. No metadata stripped from any image, including GPS (IMG-05).
6. Automatic offline caching of everything opened or changed in the last 30 days, plus Keep offline forever (OFF-02).
7. App name: **Procedures**.

### 19.2 Assumptions to confirm or overturn

Session length 30 days (AUTH-06); request-access as in-app notice (SHR-04); draft letter gaps (REV-03); no runs from inactive revisions (REV-09); assignment is informational (RUN-04); image verification needs ≥ 1 image (EDIT-11); comments may have images and are append-only (RUN-20/21); issue count reflects current state (RUN-23); images accumulate rather than replace (RT-03); 30 s lease, 2 s/10 s text commits (RT-04/05); latest locked revision text of every accessible procedure always cached (OFF-02c); 5-min skew threshold (SYNC-06); discrepancy handling (SYNC-10); zip as default export (EXP-03); frontend framework choice (§15.1, chosen: Svelte 5).

Added while building M3 (sharing and folders):

- **Folder owners are editors of the contents, not owners.** Each item has exactly one owner (§5.1), so owning a folder gives editor access to everything inside it.
- **"Share with everyone" is link sharing.** Anyone signed in can open it by URL, but it doesn't appear in their Shared with me or search results; otherwise every public procedure would show up for every user (SHR-07, UI-07).
- **Moving to My Procedures needs the owner.** Editors can move items between folders they can edit, but only the owner can move an item to their own root.
- **Ownership transfer** is owner-only, goes to someone who has signed in at least once, and leaves the previous owner with editor access.
- **Who sees the sharing list:** editors and the owner. Viewers see only the owner's name.
- **Access requests** can be granted or dismissed by the owner or any editor; only the owner gets the notice.
- **Limits:** folders nest at most 32 deep; 200 share invitations and 50 access requests per user per hour (SEC-06).

Added while building M4–M6 (editor, runs, photos):

- **A step's values are locked while it's resolved.** To change a verification on a completed or skipped step, Undo it first. This keeps "completed" meaning "completed with these values".
- **Guided order is substeps first, then their step.** A step can only be completed once its substeps are resolved, so "next" goes 1.1, 1.2, then 1, then 2.
- **Dropping a substep onto a step** makes it that step's first substep. Steps can only be dropped between steps.
- **Locking needs at least one step**, and the content must pass the same limits as everything else (titles ≤ 200 characters, etc.); the lock is refused with the reason otherwise.
- **An editing session's snapshot** is saved when the editor disconnects, plus one at lock (EDIT-17). Restoring replaces the draft as a new change.
- **Text-verification leases** last 30 s after the last heartbeat; heartbeats are sent every 10 s while the field is focused (RT-04).
- **Uploads:** compressed copies ≤ 10 MB, thumbnails ≤ 1 MB, originals ≤ 50 MB; 1,000 uploads per user per hour (SEC-06).
- **HEIC:** converted wherever the browser can decode it (Safari). Elsewhere it's refused with an explanation; iPhones already send JPEG when photos are added through the browser.

### 19.2a Added in v0.3 (Part II)

Personal workspace is single-member and can't be archived (WS-03); procedures that reference parts can't change workspace (WS-10); tracking mode frozen once stock exists (PART-05); void is irreversible (PART-20); 6 decimal places (UNIT-04); location depth 16 (STK-01); expired stock still available (STK-07); 90-day least-squares low-stock projection (STK-14); pick pre-fill order, earliest-expiring then oldest (MAKE-07); label sizes and 4 mm 3D text (LBL-02/03); InvenTree migration from its CSV exports (TRC-06); Workspace DO owns inventory data, D1 owns membership (INV-01); limits (INV-05).

Decisions made while grilling are logged with reasons in [inventory-decisions.md](inventory-decisions.md); deferred work is in §30.

### 19.3 Accepted risks

- **R1:** iOS PWAs sync only while open, and storage can be evicted if not installed or unused. Mitigations: OFF-05, OFF-06, AUTH-08.
- **R2:** HLC ordering can be skewed by a badly wrong device clock. Mitigation: SYNC-06 flagging.
- **R3:** Free-tier limits can change. Mitigation: PLAT-05 dashboard, §15.2 re-verification.
- **R5:** Inventory is online-only (STK-15) and completing runs needs a connection (MAKE-07): a launch site with no signal can do every step offline but must finish the run later.
- **R4:** Photos keep GPS, so sharing a run (especially "share with everyone") reveals where photos were taken. Mitigation: IMG-05b notice.

---

# Part II — Inventory (v0.3)

Part II adds workspaces, a parts catalog, part numbers, BOMs, stock, and procedures that make parts. The decisions behind it, with Cooper's reasoning, are in [inventory-decisions.md](inventory-decisions.md) (D1–D84). Requirement IDs follow the Part I rules (§0). Acceptance tests are in §18.2.

## 20. Workspaces (`WS`)

- **WS-01** A **workspace** SHALL be the top-level container for procedures, folders, parts, part categories, locations and stock. Every procedure, folder, part, location and stock item belongs to exactly one workspace.
- **WS-02** Any signed-in user SHALL be able to create a workspace (name ≤ 100 chars) and becomes its first **Admin**.
- **WS-03** A user MAY have one **personal workspace**, which replaces **My Procedures** (amends SHR-05). It has exactly one member, can't gain members, and can't be archived. **[ASSUMED]** *(Amended v0.4: it is made only when the user asks for one, never at sign-in, so people who join a team through an invite land in that team's workspace and don't end up with a personal one by accident (D85). Existing users with procedures or folders of their own get one in the upgrade.)*
- **WS-04** Workspace roles SHALL be **Admin**, **Editor** and **Viewer**:

  | Role | Can do |
  |---|---|
  | **Viewer** | See everything in the workspace (procedures, runs, parts, stock, history); export. Can't comment or change anything. |
  | **Editor** | Everything §5.1 gives a procedure editor, for every procedure in the workspace, plus: create and edit parts, lock part revisions, mark parts obsolete, manage locations, perform stock operations, complete runs that make parts. |
  | **Admin** | Everything an editor can, plus: members, roles and invite links; the category tree, year stamp, kind letters and counter width (§22); voiding parts; archiving the workspace. |

  A user's role on an item SHALL be the highest of their workspace role and any item-level grant (§5).
- **WS-05** Admins SHALL be able to add members by email (a pending membership activates on that email's first sign-in, as SHR-03), change roles, and remove members. A workspace SHALL always keep at least one admin: the last admin can't leave, be removed or be demoted.
- **WS-06** Admins SHALL be able to create **invite links**. A link grants **Editor or Viewer, never Admin**; MAY carry an expiry time, a maximum number of uses and an email-domain restriction; and can be revoked at any time. A signed-in user who opens a valid link SHALL join at once with no approval step. Invite links SHALL NOT bypass the sign-up allowlist (AUTH-09).
- **WS-07** Admin SHALL be granted only by an existing admin, by hand, to an existing member.
- **WS-08** Removing a member or revoking a role SHALL take effect immediately, as SHR-08.
- **WS-09** Admins SHALL be able to **archive** a workspace (read-only, hidden from default lists) and unarchive it. Workspaces SHALL NOT be deletable.
- **WS-10** Procedures, BOMs and stock SHALL reference only parts in their own workspace. A procedure that references parts SHALL NOT be movable to another workspace; one that references none MAY be moved by someone who is an editor in both. **[ASSUMED]**
- **WS-11** Item-level sharing (§5) SHALL keep working for procedures and folders, so a single item can be shared with someone outside the workspace. Outsiders see referenced parts' names and IPNs but can't open parts or stock. **"Share with my org" SHALL be removed** (amends SHR-02b); "everyone with the link, view-only" stays.
- **WS-12** System admins SHALL see a list of workspaces with member counts and storage use, and SHALL NOT see their contents (as ORG-06).
- **WS-13** Every membership, role, invite-link and archive change SHALL be audited (AUD-01).

## 21. Parts (`PART`)

### 21.1 What a part is

- **PART-01** A **part** SHALL be a definition (what a thing is). **Stock** (§24) is the physical things. Parts and stock are separate records and separate screens.
- **PART-02** A part SHALL be one of four kinds, fixed at creation (four choices in New part, in this order):
  - **Designed:** something we design, **counted in whole items** (no unit form to choose; one made before this rule keeps its form until changed to count, and can't be changed to another). It has revisions (§21.3) and a preferred source of **Make** or **Buy** (a hint, not enforced: a designed part may be both made and bought from a shop).
  - **Catalog:** off-the-shelf, **counted in whole items** (no unit form to choose). No revisions; always bought. A liquid that's bought is a raw material (RAW-15).
  - **Raw material:** stock bought in sizes and cut to fit, such as 6061-T6 plate or 4130 tube: one part per material and shape, each piece carrying its own size (§30); or a **liquid** (RAW-15). No revisions; always bought.
  - **Recipe** (PART-03): a mix made inside whatever uses it; **a liquid** (no unit form to choose), never tracked or stocked.

  A part made before a kind's form was fixed keeps its form until it's changed to the kind's, and can't be changed to another.
- **PART-03** A **Recipe** is its own kind wherever users see it: in New part, the parts list's kind filter, the part's tag and CSV import/export (`recipe`). In the data it's a designed part flagged **Mix** (an intermediate such as a propellant mix; a "phantom assembly"), so it keeps revisions and a BOM, and is numbered with the recipe letter (IPN-01). It can't become a designed part or back. The app SHALL call it a **Recipe**, since "mix" reads as a mix of parts and these are usually made by mass; "mix" stays the name in the data, the API and these requirements. A mix SHALL NOT hold stock: it has no Add stock action and never appears in stock lists or counts. Its BOM is a recipe per one canonical unit of the mix (§25, BOM-04). It is made and used up inside a single run (MAKE-09).
- **PART-04** A part SHALL have: name (plain text, ≤ 200 chars), description (Markdown as EDIT-05/06, ≤ 50,000 chars), category (a leaf, §22), unit form and conversions (§23), tracking mode (PART-05), photos (D81, rules of §11), parameters (PART-06), notes (plain text, ≤ 10,000 chars), estimated price (PART-14), minimum quantity (STK-14), and, for designed parts, **design mass**, estimated **build time** (hours) and default **lead time** (days).
- **PART-05** Every part SHALL have a **tracking mode**: **Serial** (each unit has its own serial number), **Lot** (stock comes in lots) or **Quantity only** (bulk: how much there is at each place, no lots or serials; stored as `none`). When a part is created the app SHALL suggest one: Serial for designed parts with an expected quantity under 10; Lot for designed parts with 10 or more, and for catalog parts marked *expires* or *flight-critical*; None otherwise. The user can always change the suggestion. Tracking mode can't change once the part has stock. **[ASSUMED]**
- **PART-06** Parts SHALL support **parameters**: name, value (text or decimal) and optional unit, ≤ 50 per part. Admins MAY define **parameter templates** on a category; parts created in it are prompted for those parameters. A template MAY be marked **required**: a part can't be created in that category without a value for it, and its value can't be cleared or the parameter removed while the part is filed there. A part filed there before the template became required (or moved into it) SHALL show the parameter as **missing** in its Parameters section and on its page header, not be blocked. Parameters SHALL be searchable and filterable. A part with none SHALL show no Parameters section except while it's being edited. Parameter rows typed while an earlier row is saving SHALL NOT be lost: saves go one at a time, in the order the rows were left.

### 21.2 Identity, suppliers, price

- **PART-07** Our IPN (§22) SHALL be the primary identifier everywhere: lists, labels, exports, BOMs. Manufacturer part numbers are secondary.
- **PART-08** Catalog parts SHALL have a manufacturer and **MPN**, plus any number of alternate manufacturer/MPN pairs.
- **PART-09** A part SHALL have 0..N **supplier listings**: supplier name, SKU, URL, **pack size in any unit compatible with the part** (a 200 g pack of resin, a 50 m² roll, a bag of 100), price breaks (quantity → USD), minimum order quantity, and lead time (days). For designed parts bought from a shop, a listing SHALL name the **revision** it applies to.
- **PART-10** Money SHALL be USD only in v1, stored with an explicit currency code so other currencies can be added without migrating data.
- **PART-11** **Estimated price** SHALL default to: catalog parts, the preferred supplier listing's unit price at its minimum order quantity; designed parts made in-house, the BOM cost roll-up (BOM-05); designed parts bought, the preferred listing for that revision. It can be overridden by hand. No labor cost in v1.
- **PART-12** **Actual price** lives on stock (STK-08), not on the part.

### 21.3 Revisions

- **PART-13** Designed parts SHALL have revisions lettered as REV-03, with **at most one draft** (REV-01). A new part starts with draft Rev A. A new revision SHALL be creatable only when the latest is locked and starts as a copy of it (REV-02).
- **PART-14** Starting a new revision SHALL require a confirmation dialog explaining that it creates a draft and changes nothing current until it is locked. A draft doesn't supersede anything. Any editor MAY mark an abandoned draft inactive.
- **PART-15** **Locking** a revision SHALL use the REV-04 dialog (**THIS CANNOT BE UNDONE**, revision letter, explicit confirm, every time). Locking freezes, for that revision: BOM, design mass, parameters, description, photos, unit form and conversions. The server SHALL enforce this (as REV-05). Locked revisions are never unlocked, by anyone; a mistake is fixed with a new revision.
- **PART-16** These SHALL stay editable on any part, with history: supplier listings, estimated price, minimum quantity, preferred make/buy, build and lead time, notes, obsolete state. Catalog parts have no revisions, so all their fields stay editable, with history.
- **PART-17** Locking a revision **supersedes** the previous locked revision. Superseded revisions stay usable; everywhere they appear (BOMs, procedures, stock) they SHALL show "Superseded by Rev X".
- **PART-18** A designed revision SHALL be lockable only when: it has a name, a leaf category and a unit form; every BOM line pins a **locked** revision; and the BOM has no cycle and is ≤ 16 levels deep.

### 21.4 Obsolete and void

- **PART-19** Any editor SHALL be able to mark a part **Obsolete** and back. Obsolete parts are hidden from pickers and default lists; existing stock, BOMs and procedures that use them keep working and show an Obsolete badge.
- **PART-20** Admins SHALL be able to **Void** a part (meant for parts created by mistake or for restructuring). Voiding SHALL require typing the part's IPN and a reason, and the dialog SHALL list everything that depends on it (stock, BOMs, procedures, mixes). A voided part is stamped VOID with who, when and why, becomes read-only, is hidden everywhere except by direct URL and search with "Show void", and its number is never reused. Everything referencing it SHALL show a VOID badge. Void is not reversible. **[ASSUMED]**
- **PART-21** Parts SHALL NOT be deletable.

### 21.5 Editing and history

- **PART-22** Part pages SHALL be read-only until the user turns on **Edit mode** (a toggle in the page header). In edit mode, field changes SHALL be visible live to everyone viewing the part (≤ 1 s p95), with presence showing who is editing which field. Text fields use the run text-lease model (RT-04/05): one editor per field at a time, live keystroke broadcast, committed on blur, after 2 s idle and at least every 10 s.
- **PART-23** Every committed part change SHALL be an append-only event in the workspace ledger (STK-13): who, when, field, old → new. A part's **History** tab SHALL list them. No API edits or deletes them.
- **PART-24** Users SHALL be able to **copy** a part (same workspace) and **export/import part bundles** between workspaces (TRC-07). A copy gets a new number and records the part it was copied from. When another team wants to change a part they don't own, they copy it; revisions are for the original part's own line.

## 22. Part numbers and categories (`IPN`)

- **IPN-01** Every part SHALL get an auto-generated **internal part number (IPN)** that never changes, with its **category** written beside it:

  ```
  {kind}{number}[{revision}] · {year}{category codes}
  S 00012 B · 27 L AV
  ```

  - **kind:** one character per kind, set by admins (default `S` designed, `C` catalog, `M` material (raw material), `R` recipe or mixture (PART-03: designed, never stocked); all different, and different from the procedure letter, PROC-04). The material and recipe letters stay open until the first part of that kind.
  - **number:** the workspace counter (IPN-02), zero-padded to the workspace's width.
  - **revision:** designed parts only.
  - **category** (`27LAV`): where the part is filed now: a leaf of a year's tree, written as that year (two digits) and its path's codes (IPN-05). It is a field of the part, not part of its number: an editor can move the part to another category at any time (**Change category**), the number stays, and the move is recorded in its history. The part's page, the parts list, search, pickers and labels show it beside the number; after a move the app SHALL offer new labels for the part and its stock (old labels still scan: the QR code points at the record).
  - **A material has no category:** its IPN is `M00005` (6061 prismatic stock) and its pieces are filed instead (RAW-12), a piece written `M00005 · 27CAS · LT3-1`: the material, the piece's filing (2027, Composites › Aerostructures) and its lot and offcut (RAW-06). Identical pieces bought together stay one lot with one label; a cut makes the next offcut number. A stock item of any other part is written with its part's category: `S00012A · 27LAV · SN4`.
  - Parts numbered when the year and category were in the number (`S26LAV_00012_A`, a recipe's `S`, a material's `R26RAL_00005`) were renumbered once (`S_00012_A`, `R_00014_A`, `M_00005`), keeping their numbers and revisions; their old IPNs are kept as former IPNs, so old labels and searches still find them. Each was filed where its number said (a designed part: its latest locked revision's); a material's pieces were filed where the material had been.
  - *(Amended v0.3.)* Part numbers have **no underscores**: `S00012B`, `C00013`, `M00005`, `R00014A`. The kind letter and revision are letters and the number is fixed-width digits, so it still reads unambiguously and is narrower. Existing parts were renumbered once (`S_00012_B` → `S00012B`), keeping the old form as a former IPN, so searches and printed labels still find them; typed with underscores, a number still decodes. The part page doesn't list a former number that differs only by underscores.
- **IPN-02** The **number** SHALL come from a single counter per workspace shared by every kind. It is the part's identity: never reused (void included), never changed, and the same across all revisions and categories. Its width (4–6 digits, default 5) is set when the workspace is created and can't change. When the counter is exhausted, part creation SHALL be refused with an explanation. The kind letters are fixed once the first part exists.
- **IPN-03** Every revision SHALL have a full IPN that never changes once created. A part's page SHALL show its IPN and any former ones. Search SHALL find a part by any of its IPNs (former included) and by its bare number.
- **IPN-04** The **year stamp** SHALL be a workspace setting changed only by admins. It SHALL NOT be a choice in part creation (no year dropdown); a part is filed in the current year's tree. It never advances on its own.
- **IPN-05** Each year has a **category tree**, edited only by admins:
  - Arbitrary nesting, up to 6 levels.
  - **Every code on the same level is the same width (1–3 characters) across the whole tree for that year.** Codes are uppercase letters and digits, unique among siblings.
  - Children belong to their parent: the same code under different parents can mean different things.
  - **Parts sit only on leaf categories** (raw pieces may be filed on any, RAW-12). Branches may have different depths.
- **IPN-06** Codes, names, code widths and positions SHALL always be editable: part numbers don't hold them, so a code change changes what's written beside the parts (and the app says to reprint their labels), never their numbers. A category that parts are filed in SHALL stay, and stay a leaf; one that raw pieces are filed in SHALL stay. Move them first.
- **IPN-07** When an admin sets a new year stamp, the app SHALL copy the current tree as the starting tree for the new year. The previous year's tree is archived read-only; parts filed in it keep showing its codes (`26LAV`) until moved. Changing the year stamp SHALL require a confirmation dialog that explains this.
- **IPN-08** A new revision keeps the part's number, with the next letter, and its category.
- **IPN-09** Filing a part in the new year's tree is an ordinary category change (IPN-01): same number, recorded in its history.
- **IPN-10** Part creation SHALL use **cascading dropdowns**: each level's choices are the children of the previous choice, ending at a leaf. The IPN the part will get SHALL be previewed live.
- **IPN-11** The category editor SHALL show, for each category, its code as written beside part numbers and the parts filed under it; part creation SHALL preview the next IPN with the category beside it. It SHALL be the browse structure for parts (no separate part folders).
- **IPN-12** The app SHALL auto-generate a **"How to read our part numbers"** diagram for each year (SVG; annotated example IPN with each segment's meaning and code table), viewable by all members and exportable.
- **IPN-13** The IPN validation, generation and decoding logic SHALL live in `procedures-core` and be property-tested: every generated IPN decodes back to the same kind, number and revision.

## 23. Units and materials (`UNIT`)

- **UNIT-01** Every part SHALL have a **unit form**: Count for a designed part, by shape for raw material (§30), and for catalog parts and recipes picked in part creation with a segmented toggle (icon per form, a longer explanation on hover/long-press):

  | Form | Stored as | Typical | Enter also as |
  |---|---|---|---|
  | **Count** | each | bolts, boards, motors | mass, if unit mass is known |
  | **Length** | meters | bar, rod, tube, wire, filament, tape | mass via linear density (g/m) |
  | **Area** | square meters | sheet, plate, fabric, film | mass via areal density (g/m²) |
  | **Liquid** | grams | resin, solvent, oil | volume via density (g/mL) |

- **UNIT-02** Liquids SHALL be **stored and displayed by mass** and may be entered by mass or volume.
- **UNIT-03** Quantity inputs SHALL accept any unit of a compatible dimension, metric or imperial (e.g. `mm cm m in ft yd`, `mm² cm² m² in² ft² yd²`, `mg g kg oz lb`, `mL L fl oz qt gal`), and convert using the part's conversion factors. A conversion that needs a missing factor SHALL be refused with a prompt to set it.
- **UNIT-04** Quantities SHALL be stored as canonical decimal strings (as RUN-16), Count as whole numbers. **[ASSUMED]** Up to 6 decimal places in the canonical unit.
- **UNIT-05** Display SHALL use the canonical metric unit with a sensible prefix (mm/m, g/kg). A per-user setting SHALL add imperial in brackets.
- **UNIT-06** Using part of a length, area or liquid stock item SHALL reduce that same item's quantity (300 mm off a 1 m bar leaves the same item at 700 mm).
- **UNIT-07** Unit conversion SHALL live in `procedures-core` with tests for every unit listed in UNIT-03.

## 24. Locations and stock (`STK`)

- **STK-01** Each workspace SHALL have a **location tree** (≤ 16 deep **[ASSUMED]**) with one default root location. Using more than the root is optional. Locations can be renamed and moved, and marked inactive only when empty. They can't be deleted.
- **STK-02** A **stock item** SHALL have: part (and locked revision, for designed parts), quantity (in the part's canonical unit), location, serial number or lot (per tracking mode), status, actual unit price, measured mass (serial items), expiry date, supplier and supplier lot/serial, notes and photos.
- **STK-03** By tracking mode: a **Serial** item always has quantity 1; a **Lot** item holds one lot at one location (a lot split across locations is several items with the same lot); a **Quantity only** item holds the untracked quantity of one part (revision) at one location, and adding to it merges.
- **STK-04** Statuses SHALL be **OK**, **Damaged**, **Scrapped**, **Consumed** and **Installed**. The UI SHALL word the two "used" states so they can't be confused: **Used up in …** (consumed, gone into something, not removable) and **Installed in … (removable)**. A serial child is installed; lot and untracked children are consumed.
- **STK-05** Editors SHALL be able to perform, online only: **Add**, **Move**, **Adjust** (count correction, reason required), **Split**, **Mark damaged / scrapped / OK**, **Use up** (outside a procedure, reason required), **Install** into a serial item and **Uninstall** back to a location.
- **STK-06** Stock SHALL **never go negative**. The server SHALL validate every operation against current stock in one serialized transaction and refuse it with the shortfall otherwise. There is no override in v1.
- **STK-07** Only **OK** stock that isn't installed counts as available. Expired lots are flagged but still available. **[ASSUMED]**
- **STK-08** **Add stock** SHALL take: quantity in any compatible unit or as packs of a supplier listing, **total paid** (→ actual unit price = total ÷ quantity in the canonical unit), supplier, supplier lot/serial, expiry, location and photos. No shipping or tax allocation in v1. *(Amended 2026-12-16.)* Stock added without a total paid SHALL be valued at its part's **estimated price** (PART-11; a raw piece at its mass × the price per kg, RAW-04) wherever stock is valued (a part's stock, the item page, exports), and the UI SHALL say when a value is estimated.
- **STK-09** Serial, lot and batch numbers SHALL be generated in **fixed formats**, without leading zeros: serials `SN1`, `SN2` … per part number; lots `LT1` … per part number (`LT`, the same length as `SN`); mix batches `B1` … per mix part. Numbers given before this (`SN001`, `L0003`, `L0003-1`) are rewritten once the current way (`SN1`, `LT3`, `LT3-1`), unless that code is already taken on the part; printed labels still open the item, since the QR code names it. A raw-material offcut is a **piece** of its lot: `LT3-1`, `LT3-2` …, found by searching for that code (RAW-06). Numbers continue across revisions and never restart; the UI SHALL say so wherever a serial number is assigned or shown next to a revision. Supplier lots/serials are kept separately.
- **STK-10** Installing SHALL link a serial item to a serial parent (lot and untracked stock is consumed instead, STK-04). A serial item SHALL show its **contents tree**. Uninstalling returns the child to a chosen location with status OK; both directions are history events.
- **STK-11** Every stock operation SHALL be an append-only event in the **workspace ledger**: who, when, operation, items, quantities before → after, reason, and the run that caused it, if any. The ledger SHALL be **hash-chained** (as HIST-03) with a "history verified" indicator. No API edits or deletes events.
- **STK-12** History views SHALL exist per stock item, per part and per location, filterable by operation and user.
- **STK-13** Stock and part changes SHALL appear for other viewers within ≤ 1 s p95 (as RUN-09).
- **STK-14** A part MAY have a **minimum quantity**. The workspace SHALL have a **Low stock** list of parts at or below their minimum, and every part with a minimum SHALL show a **projected date** it will reach the minimum, from a least-squares line through its net usage over the last 90 days **[ASSUMED]**, uses and stocktakes alike (STK-16) ("not enough history" when there are fewer than 3). No reordering or purchase orders in v1.
- **STK-16** Every part revision SHALL have a **projected runout date**: when its available stock (STK-07) reaches zero, by the STK-14 line through the last 90 days of **uses** (use up, scrap, install) and **stocktakes** (count corrections, whatever they found: less counts as use, more cancels use, the same steadies the rate). The line ends at today, so a quiet stretch since the last use pushes the date out; history shorter than a day (a shelf counted in a minute) is read as that much over one day, not as a rate per minute. The date, with the uses and stocktakes it rests on, SHALL show on the stock item's page (for its revision), on the part's stock section (all revisions) and on each row of the stock list. The **stock list** SHALL show **one row per part revision** with the total quantity of the items that match its filters, their serials or lots (the first three and a count), their place (or how many places), and damaged or installed counts; it sorts as INV-06 does, a row taking its first item's place (largest quantity: the row's total). A row of one item opens that item; a row of several opens the revision's list of serials, lots or places, with the list's filters kept and a **Show all**.
- **STK-17** A stock item MAY have a **name** of its own (at most 100 characters, e.g. "Fin stock"), given when it's added or changed on its page (recorded in its history). It SHALL be shown after the item's code on its page, in stock lists, in pickers and on its label, and stock search SHALL find it. Offcuts keep their piece's name.
- **STK-18** *(Added 2026-12-17.)* A designed part's stock item SHALL be changeable to another **locked revision** of its part, from its page (**Change revision**, also in its ⋯ menu, beside an **Open part**), after a warning that it then counts as that revision everywhere (label, part number, BOMs, runs, build check), and with a required reason. Its history SHALL record the change, from and to, with the reason. For an item made to one revision that matches another exactly (the design didn't change, or they're interchangeable).
- **STK-15** Inventory SHALL be **online-only** in v1: no offline stock or part writes. Cached procedure revisions (OFF-02) SHALL carry the names and IPNs of the parts they reference so they render offline.

## 25. Bills of materials (`BOM`)

- **BOM-01** A designed revision SHALL have a BOM: ordered lines of part (with a **pinned revision** for designed parts), quantity (entered in any compatible unit, stored canonically), reference designators, notes and 0..N substitute parts. ≤ 500 lines.
- **BOM-02** Pinned revisions SHALL never change by themselves. A line whose pinned revision is superseded, obsolete or void SHALL show a flag, and a draft parent SHALL list all such lines at the top of its BOM. **Bump to latest** SHALL update one or all lines of a draft to the latest locked revisions.
- **BOM-03** A BOM SHALL NOT contain its own part at any depth, and SHALL be ≤ 16 levels deep. The server SHALL check both on every edit and on lock.
- **BOM-04** A **mix** BOM is a recipe per one canonical unit of the mix (e.g. per 1 g, shown per kg). Using a mix in a parent BOM scales its recipe.
- **BOM-05** BOMs SHALL show roll-ups for **estimated cost** and **design mass** through all levels, with every line that lacks a price or mass flagged rather than silently counted as zero.
- **BOM-06** A **Build check** SHALL show how many of a revision can be made from available stock (STK-07) one level down, and the shortfall per line for a chosen quantity. Mix lines expand to their ingredients.
- **BOM-07** BOMs SHALL be exportable as CSV, flattened and indented, with cost and mass (TRC-05).
- **BOM-08** **KiCad BOM import** SHALL match lines to catalog parts by MPN, create the missing ones in bulk (category chosen once for the batch), and group reference designators per line. Passives become catalog parts.
- **BOM-09** *(v0.3)* A designed part's page SHALL show a **build timeline**: how long N of a revision (1 by default) would take to build if started today. Its BOM is expanded (recipes into their ingredients); each line is **in stock** (counted from available stock, STK-07, unless switched off), **made** (by the procedure whose locked revision most recently declared it as an output, MAKE-01, in ⌈quantity ÷ output per run⌉ runs) or **bought** (catalog, raw and *buy* parts). A made part takes its lead time (PART-16) or its hands-on build time (runs × the procedure's build time, MAKE-11, else the part's) at 8 h a day, 7 days a week, whichever is longer; a bought part its preferred supplier's lead time, else its own, else **two weeks** (flagged as assumed). Everything starts as soon as it can: bought parts are ordered today and a part is made once everything under it is in. The chain that sets the finish date is highlighted, total hands-on hours are shown, and parts with no lead or build time, or no procedure, are named. A Gantt chart on a computer; stacked bars on a phone. Read-only: viewers see it too. (Goals with due dates, which this grew out of, are paused: `docs/drafts/work-schedule.md`.)
- **BOM-10** *(Added 2026-12-17.)* A BOM line of a **serial** part SHALL say how it goes into the part: **Fitted** (installed in what's made, and removable later; the default) or **Used up** (it becomes this part, like a section cut into a tube). Any other part is always used up. A procedure that makes the part SHALL take that as its default for each such input, and MAY choose the other way for itself (shown beside the BOM's way); completing a run installs or consumes accordingly (MAKE-02). Changing a locked revision's line takes a new revision, as any BOM change. A part a run fitted that was really used up SHALL be markable **Used up, not fitted** on its own page: it comes out of what it's in and is used up in that run, so what the run made still traces to it (TRC-02).
- **BOM-11** *(Added 2026-12-17.)* A BOM line MAY be a **split**: this part is cut out of the line's part together with other parts (an airbrake tube and its four flaps out of one section). The line is for one of that part and says how many of this part one gives (a whole number, 1 to 1000) and the **share** of its cost and mass those carry between them (a percent, more than 0, at most 100), defaulting to what the other parts split out of it leave. A BOM splits a given part once; a recipe is never split, nor split into. Roll-ups (BOM-05) and exports (BOM-07) carry each piece its share (40% between four flaps: 10% each); the part's page lists what's split out of it with each share, and says when the shares don't add up to 100%. Build check and **Enough for** count whole parts: 3 sections are enough for 12 flaps, and 5 flaps need 2. A procedure making several parts split out of one part SHALL use **as many of it as the output that needs most** asks for, not their sum (1 tube and 4 flaps take one section, 8 flaps take two), used up; when it doesn't make every part the split gives, it SHALL say so, without blocking (the rest can be scrapped at completion).

## 26. Procedures that make parts (`MAKE`)

- **MAKE-01** A procedure revision MAY declare **outputs**: 0..20 lines of part revision + quantity **made by one run**. Quantities are part of the procedure, not chosen at run start.
- **MAKE-02** A procedure's **inputs** SHALL be derived: the sum of every output's BOM × its quantity, with mixes expanded into their ingredients; plus **process materials** declared on the procedure (part + quantity, e.g. solvent, cups, peel ply); plus explicit **Install** and **Uninstall** lines (for assembly and teardown procedures). *(Amended 2026-12-17:)* a serial part from a BOM is fitted or used up as BOM-10 says, and parts split out of one part share it (BOM-11). A fitted part goes into the serial item made whose BOM lists it (when a run makes several), else the first one. The editor SHALL present this as one "This procedure makes / uses / installs / removes" panel, with an empty-state explanation of how to write a teardown procedure.
- **MAKE-03** A procedure revision that declares outputs or inputs SHALL be lockable only when every part revision it references is locked. When a referenced revision is later superseded, the procedure SHALL show "Makes a superseded revision" (or "uses") and stay runnable. Locking a new part revision SHALL prompt the editor to start new revisions of the procedures that make it.
- **MAKE-04** A new verification type **Part** (amends EDIT-08) SHALL let the user pick or scan the specific stock item(s) used for an input line at a step, with quantity. Offline, a scanned code is recorded and resolved at completion. For raw material the quantity is in whole blanks (RAW-09), and a scanned piece is pre-filled with as many as are still to pick, up to what it gives. The completion screen SHALL start from what part checks recorded, raw material included, and SHALL also have **Scan a label**: a scanned stock item is added to the input it can be used for (refused, with why, when it's for none).
- **MAKE-05** A **number** verification MAY be linked to an input line. Its value (with its unit) becomes that input's default consumed quantity at completion.
- **MAKE-06** Starting a run SHALL show the build check (BOM-06) as a warning, not a block.
- **MAKE-07** **Completing a run SHALL be online-only** (amends OFF-03, SYNC-11 for all runs). For procedures with outputs or inputs, the completion screen SHALL show a **pick panel**: for each input, the stock items and quantities used, pre-filled from Part verifications, then linked numbers, then planned quantities taken from available stock earliest-expiring first, then oldest **[ASSUMED]**; for each output, the good quantity, scrapped quantity with a reason (counted as a run issue, RUN-23), the auto-assigned serials/lot, and the destination location. *(Amended v0.4.)* What's used SHALL follow what was **made, good and scrapped**: two good and one scrapped from a run planned for one uses three blanks and three times the BOM, and the pick panel re-plans as the numbers change. Making more than planned, or picking other than what's needed, SHALL be shown as a warning before completing, which the user confirms (`over_plan`) to complete anyway; the server refuses an over-plan completion that isn't confirmed.
- **MAKE-08** Completion SHALL be **atomic**: the run's completion and every stock posting succeed together or not at all. If any input is short, completion SHALL be refused with the shortfall list (no override, STK-06).
- **MAKE-09** When a run uses a mix, completion SHALL create a **batch record** (batch number, amount mixed, amount used, waste, the input lots, and the run's measurements). Outputs SHALL link to the batch.
- **MAKE-10** Output stock SHALL link to the run that made it and its procedure revision (TRC-02).
- **MAKE-11** A procedure revision SHALL have an estimated **build time** (hours). Part lead times (PART-09) and build times are kept now for the future schedule view.
- **MAKE-12** An open run's stock SHALL be **takeable at the start**, before the steps, so it's ready at the bench: the run page shows what's still to get with **Get stock**, which picks and cuts it (blanks are cut as RAW-05, each its own piece) and takes it from stock as used by the run. It's also takeable from a stock item's **Use** and **Cut** dialogs, which SHALL ask each time what it's for, with nothing chosen to start with: **Use it**, **Use it in a run** (then which of the open runs that use the part) or, when cutting, **Keep both pieces** (RAW-14). Only what's used as it is can be taken early (not parts fitted, nor what goes into a mix). Taking is online, editor-only, idempotent on its `take_id`, and refused once the run is complete or canceled. Completion counts what was taken and asks only for the rest.
- **MAKE-13** An open run that uses stock SHALL be **canceled**, not just marked inactive (amends RUN-05): online, from its menu, with each line taken for it going **back to stock** by default (a cut blank goes back as its own piece) or marked **scrapped**. The release and the inactive event happen together; a retry gives nothing back twice. A bare inactive event on such a run is refused. A canceled run can't take stock or be completed; un-canceling it opens it again with nothing taken, so its stock is taken again.
- **MAKE-14** *(Added 2026-12-17.)* A draft procedure revision whose parts have newer locked revisions SHALL say so above its Parts panel, each part from and to, with **Bump all to latest**, as a part’s BOM does (BOM-02).

## 27. Labels and scanning (`LBL`)

- **LBL-01** Parts, stock items and locations SHALL each have a **QR code** encoding a short app URL (`/q/{code}`) that points at the record, not the IPN, so re-filing never breaks a label. Opening it with any phone camera opens the record (after sign-in).
- **LBL-02** A label SHALL say, by priority: the **IPN** (which carries the revision, so there's no revision line) and the **serial, lot or piece** (`SN1`, `LT3-1`) together on the first line, big and bold (`M00003 LT1`), since those two look it up, shrunk to fit and never cut; then, smaller: the category or filing and the part's name on one line (`27TML · 6061 Rectangular Bar`), which runs on into spare room and is otherwise cut; a raw piece's **size on a line of its own** in inches to a fixed two decimals, as raw stock is measured (`1.00×2.00×4.00 in`, `Ø1.00×36.00 in`, `Ø1.00×0.07w×12.00 in` for a tube), so its width is known and it is never cut; then the piece's own name, and where it came from. Lines that don't fit are left off from the bottom. Each label SHALL export as **SVG** (QR + those lines), **PNG** and **PDF** sized for Brother DK 62 mm continuous and 29 × 90 mm rolls and Avery 5160 sheets **[ASSUMED sizes]**; as a **QR-only SVG**; and as **.txt** (IPN, code, name, the rest). Several labels (e.g. every serial from a run) SHALL export as one sheet.
- **LBL-03** Each part and stock item SHALL export a **3D text label** (IPN, revision, name; no QR) as **STL** and **3MF**, generated in the browser, 0.1 or 0.2 mm thick, at the smallest legible size for a 0.4 mm nozzle **[ASSUMED: 4 mm cap height]**; the user scales it in the slicer.
- **LBL-04** The app SHALL have an in-app camera **scanner** using a bundled decoder (works in iOS Safari), reachable from the search box, and a **scan-to-move** mode: scan an item, then scan a location. On a touch screen the scanner SHALL open on the camera without focusing the typed-code field (no keyboard over the camera); with a mouse that field SHALL have focus, so a USB scanner can type into it.
- **LBL-05** One **search box** SHALL search procedures, parts and stock across the user's workspaces: name, any IPN, bare number, MPN, SKU and parameter values.
- **LBL-06** The label dialog SHALL print straight to a **Nelko P21** (14 × 40 mm labels) over Bluetooth, where the browser offers Web Serial (Chrome or Edge on a computer or Android): pick the printer once, then **Print on P21** prints without leaving the app. The label is drawn on the printer's own 96 × 320 dot grid with the QR at a whole number of dots per module; the darkness is adjustable and remembered on the device; the preview draws each dot round and a little spread, as thermal paper prints it; a closed lid, an empty roll or a busy printer is reported in words; several labels print one after another. The P21 is the default label size; a size picked is remembered on the device. Elsewhere (iPhone, Safari, Firefox) the dialog says so and offers the other formats.
- **LBL-07** An open run that makes parts SHALL offer **Print labels** next to what it makes, so each part can be labeled as it's built: one label per serial reserved for it, one for a lot, and the part's own label for an output with neither. Each says what the made item's label will (IPN and number, then category and name). Its QR code SHALL open the run until the run has made that item, then the item; scanned as an input to another run, it SHALL match the item by its number. The server SHALL only issue such a code for a number that's reserved for that run. Printing needs a connection.

## 28. Traceability, import and export (`TRC`)

- **TRC-01** **Where used:** a part SHALL list the BOMs, mixes and procedures that use it, per revision. Each BOM row SHALL say how much one of its latest using revision takes and how many that part's available stock (STK-07) alone is **enough for**, ignoring the other lines and substitutes (for a mix, how much of the mix), kept up to date as stock changes.
- **TRC-02** **Genealogy:** a serial item SHALL show a tree of what's installed in it, the lots and batches consumed to make it, and the run that made it, all linked. *(Amended 2026-12-17:)* when a run made several items, a part it used up is under those whose BOM lists it (under all of them when none does), and TRC-03 follows it the same way.
- **TRC-03** **Reverse trace:** a lot SHALL list everything it went into (stock items, batches, runs), recursively.
- **TRC-04** History views (PART-23, STK-12) SHALL be exportable.
- **TRC-05** CSV exports SHALL exist for: the parts list (with filters and parameters), stock on hand with value, each BOM (flat and indented, with cost and mass), and any history view.
- **TRC-06** **CSV import** SHALL create parts and opening stock from a spreadsheet with column mapping, validate every row first, report row-numbered errors, and create nothing if any row fails. It SHALL include presets for **KiCad BOMs** (BOM-08) and a **one-time InvenTree migration** (parts, categories mapped to the tree, suppliers, stock) **[ASSUMED: from InvenTree's CSV exports]**.
- **TRC-07** **Part bundles:** a part (optionally with its whole BOM tree) SHALL export as a zip (JSON + photos). Importing into a workspace SHALL give each part a new number, ask for a category for each, reuse catalog parts already present (matched by MPN), and record the source part.
- **TRC-08** AUD-01 SHALL also cover: workspace creation, membership, role, invite-link and archive changes; category, year-stamp and kind-letter changes; part create, revise, lock, obsolete and void; stock imports; and refused completions.

## 29. Inventory platform (`INV`)

- **INV-01** Each workspace SHALL have one **Workspace Durable Object** (SQLite-backed, WebSocket Hibernation) that owns its categories, parts, revisions, BOMs, locations, stock and ledger, serializes every write (STK-06, MAKE-08), keeps the hash chain (STK-11), and broadcasts changes (STK-13). D1 holds workspaces, memberships and invite links (needed for authorization on every request). **[ASSUMED]**
- **INV-02** Run completion with stock postings (MAKE-08) SHALL be made atomic by having the Run DO ask the Workspace DO to post (idempotent on the completion event ID), then record the completion; a retry after a failure SHALL produce exactly one posting.
- **INV-03** All inventory validation (IPN, units, ledger reducer, never-negative, BOM cycles, lock rules) SHALL live in `procedures-core` and be unit- and property-tested natively; the Worker calls it (as SEC-04).
- **INV-04** Inventory SHALL stay within the §15 free-tier budget at team scale: target ≤ 10,000 parts, ≤ 50,000 stock items and ≤ 500 ledger events per workspace per day. Live typing is broadcast, not persisted (RT-05).
- **INV-05** Limits (enforced on the server): category depth 6, code width 1–3, parameters 50 per part, BOM lines 500 per revision, BOM depth 16, outputs 20 per procedure, location depth 16. **[ASSUMED]**
- **INV-06** The parts list, the stock list and a location's contents SHALL offer a **sort order**, kept in the URL: parts by recently edited by me, recently edited by anyone, newest, oldest, name (A–Z, Z–A) or part number; stock by recently changed by me, recently changed by anyone, newest, oldest, part name, location, largest quantity, serial/lot or soonest expiry. "By me" puts what the caller last edited (a part's fields and revisions; a stock item added, moved, used, counted or edited) first, most recent first, then everything else by its last edit by anyone. The server sorts before applying the list limit. Names, location paths, serials and lots SHALL compare naturally (case-insensitive, digit runs by value: `SN-2` before `SN-10`). Defaults: parts and stock recently edited by me, a location's contents by part name (by place with the places inside included), a part's stock by place. Opening a category in the parts browser SHALL add a history entry, so Back (or a swipe back) returns to the level above. Low stock SHALL list the part furthest below its minimum (as a share of it) first, and the watch list the soonest to reach it first.


## 30. Raw material (`RAW`)

- **RAW-01** A raw-material part SHALL have a **shape**, fixed at creation. Each **piece** of it has a size; a **blank** is the size something needs:

  | Shape | A piece has | A blank fits a piece when |
  |---|---|---|
  | **Block** (bar, billet) | length × width × height | each of its three sizes fits, turned any way |
  | **Plate** | an outline (length × width when bought; cut corners stay part of it) and a thickness | the thickness is the same (within 0.001 in, so 1/4 in never passes for 6 mm) and a length × width rectangle fits inside the outline, turned flat any way |
  | **Sheet** (cloth, film, laminate) | an outline | a length × width rectangle fits inside the outline |
  | **Round** (rod) | length × diameter | the diameter and length are at least the blank's |
  | **Tube** | length × outside diameter × wall | the outside diameter and wall are the same (within 0.001 in); the length is at least the blank's |

  Area parts (UNIT-01) stay for material where only the amount matters.
- **RAW-02** Raw-material stock SHALL be counted in **pieces** and always lot-tracked. A stock item is a set of identical pieces of one lot at one location: adding stock takes the piece size, the number of pieces, the total paid (→ a price per piece), supplier and location, and gives the delivery its lot (STK-09), which keeps where and when it came from.
- **RAW-03** Sizes SHALL be stored in millimeters (up to 6 decimals) and shown in **decimal inches with millimeters in brackets**, `1.500 in (38.10 mm)`. Every size input SHALL take either unit through an in/mm switch, inches by default, the last choice remembered on the device.
- **RAW-04** A raw-material part SHALL have a **kerf**, the width a cut removes, default 1/8 in (3.175 mm), editable, and MAY have a **density** (g/cm³). A piece's mass is its volume × the density; a blank's estimated cost is its mass × the part's estimated price, which for raw material is per kilogram.
- **RAW-05** **Cut** on a raw piece's stock item (and a run's pick panel) SHALL cut a blank from it; **Use whole** still uses whole pieces. Outside a run a cut takes a reason, like any use. The cut dialog SHALL show a **dimensioned drawing** of the piece with the cut plane, the blank in red and what's left in green, each with its sizes in in (mm):
  - Round and tube are cut across their length, leaving the rest of the length (less the kerf). The dialog asks only for the length to cut off.
  - A block is cut across one side (the longest by default; the user may pick another), and the dialog asks only for the length to cut off: the piece cut off and what's left both keep the whole cross-section, as off the saw. (A run's blank smaller than the cross-section takes the whole slab that holds it.)
  - Plate and sheet have the blank cut from a corner of the outline, with the kerf around its inside edges. The app SHALL suggest the corner that leaves the largest rectangle and let the user try the others. What's left stays **one piece**, L-shaped (or more), so a later, longer blank can still be cut from it.
  - What's left MAY be marked scrap in the same step; nothing left means the piece is used up.
  - The dialog SHALL say plainly that the piece cut off is used, for the reason given ("Cut and use").
- **RAW-06** Cutting one of several identical pieces SHALL split it off as its own item: the same lot, the next **piece number** of that lot (`LT3-1`), and its own label. The new piece SHALL open as soon as it's cut, offering to print its label. Cutting a piece that is alone in its item keeps its item and number with the new size. A piece's price follows its volume: the share cut off goes with the blank.
- **RAW-07** A raw piece's label SHALL show its lot and piece and its size (`LT3-1 · Ø1 × 31.875 in`), and on labels with room the supplier and the date received. Its history SHALL show the size before and after each cut.
- **RAW-08** A raw-material part's stock section SHALL list its pieces with their sizes and offer a **fits** search (pieces a blank fits); the stock list's row for the part counts pieces.
- **RAW-09** A BOM line or process material of a raw-material part SHALL give a **blank** (its shape's sizes) and a whole number of blanks. **Build check**, **Enough for** and the **pick panel** SHALL count how many blanks each piece that fits would give: round, tube and block by whole cuts with the kerf (a block by the best grid of blanks over its turnings), plate and sheet by a grid estimate shown as "about".
- **RAW-10** A piece already the blank's size (every dimension cut to size is at most 0.010 in over; none under) is **preferred**: it needs no cut. Build check and the procedure's uses table SHALL say how many of the blanks available are preferred (`7 (4 preferred)`). A run's pick panel SHALL list, for a raw-material input, the pieces that fit, preferred first, then by the number of cuts each blank needs (a 1 × 2 × 13 bar for a 1 × 2 × 4 blank needs one, a 3 × 3 × 10 billet three), then smallest (offcuts before full lengths), pre-filled with as many as it needs across all the run's inputs, each with the cut drawing. Completion cuts the blanks as RAW-05/06, and the completion summary SHALL list the offcuts made, with **Print labels**.
- **RAW-11** Runout dates (STK-16) don't apply to raw material, whose pieces change size rather than number; a minimum quantity (STK-14) counts pieces.
- **RAW-12** Every raw-material piece SHALL be filed in a category, chosen when it's added (any level of the tree, so a whole branch; the one last used for that material on the device to start with), since the material itself has none (IPN-01). A piece MAY be **reserved**: then only parts filed in that category, or under it, can use it. Build check, Enough for, a procedure's uses table and a run's pick panel SHALL leave it out for any other part, and completion SHALL refuse it (the server decides). Build check SHALL still say it's there: per line, how many more the pieces reserved for other categories would give and for which (one entry per category, with its count; past two, a count that opens the list), and how many could be built using them. Re-filing or reserving is recorded in the piece's history with who did it; offcuts keep their piece's filing; a category pieces are filed in can't be removed from the tree.
- **RAW-13** A material MAY have a **default category for its pieces** (any level, as RAW-12), chosen optionally in New part and changed or cleared from its page ("Pieces filed under"). Add stock starts with it, ahead of the one last used on the device; it can still be changed for that lot. It's not the material's own category: the material still has none and its number has nothing beside it. A category that's a default stays, like one with pieces in it. Changes are kept in the part's history; a copy keeps it.
- **RAW-15** A raw material MAY be a **liquid** (resin, solvent, oil) instead of having a shape: chosen as **Liquid** beside the shapes, fixed at creation. It's measured by mass in grams (by volume once its density is set, UNIT-01), priced per gram like any measured part (from a supplier listing or set by hand), never cut and needs no blank in a BOM or a procedure. Like any raw material it has no category of its own: each lot is filed in a category when it's added (RAW-12, with its default, RAW-13), and can be re-filed. It is always lot-tracked, **a lot per container** *(amended 2026-12-16)*: each container is measured on its own, so adding several, even from one order, SHALL give each its own lot with a number of its own (`LT4`, `LT5`, `LT6`), never one lot or pieces of a lot, so nobody adds to a lot already on the shelf. Add stock SHALL take the number of containers and how much each holds (or packs of a supplier listing, each pack a container), the total paid split evenly between them.
- **RAW-17** A raw material MAY instead be **3D printer filament** (PLA, PETG, ABS, TPU): chosen as **Filament** beside Liquid, fixed at creation. Like a liquid it has no shape, is never cut and is kept by mass in grams; it can be entered in **spools** (a kilogram each unless the material sets its own **grams per spool**), and by length once its grams per meter is set (1.75 mm PLA is about 2.98 g/m), not by volume. Its amounts SHALL be shown in spools with the mass beside them, `2.4 spools (2.4 kg)`. *(Amended 2026-12-16.)* Filament is **untracked** by default: "3 spools of PETG", one quantity per place (and filing, RAW-12) that more stock merges into (STK-03). Filament for flight-critical parts is chosen as **Flight-critical** when the material is created (changeable until it has stock): it's lot-tracked with **a lot per spool**, as a liquid's containers (RAW-15), each spool partly used as it goes. Filament created before this, all lot-tracked, SHALL be made untracked once: its spools at each place and filing merge into one quantity at a quantity-weighted price, recorded in their history as done by the app; stock already used keeps its lots. The shape choice SHALL be one control: the five shapes cut to size on its top row, flat to solid (sheet, plate, block, round, tube), and under a rule, Liquid and Filament, each row's buttons the same width.
- **RAW-18** *(Added 2026-12-16.)* A container (a liquid's, RAW-15, or a flight-critical filament spool, RAW-17) SHALL have an **empty weight** (tare), filled in when it's added from its material's default (set on the material, optional), changeable on its page (recorded in its history). A **count** (STK-05) of such a container MAY be entered as the **weight on the scale**, in any mass unit: the app takes off the container's empty weight and records what's left as the count, with both weights in its history. It SHALL refuse when the container has no empty weight or the scale reads less than it. Untracked filament has no tare.
- **RAW-16** Creating a raw material SHALL first look for ones that are **probably the same**: the same shape (or both liquids, or both filament) and a name that says the same material, with other names folded (aluminum, Al and aluminum; Delrin and acetal), an alloy grade implying its family (6061 is aluminum), shape and size words ignored and a typo allowed; two names with different grades (6061, 7075) never match. If any match, the dialog SHALL list them, each opening that part, with **Go back** and **Create anyway**. It's a hint, not a rule: the person decides.
- **RAW-14** Outside a run, a cut MAY instead **keep both pieces** ("Cut in two"): the piece cut off becomes a new piece of the lot with the next piece number, its own label and its share of the price, and nothing is used, so no reason is asked. It SHALL open as soon as it's cut, offering its label (and a way to what's left when that's a new piece too). Cutting off the whole of a piece alone in its item just trims it. A run's cut is always used.
## 30. Later (not v1)

Recorded so v1 doesn't design them out: tasking and a schedule/Gantt view built from build and lead times (D15); CAD upload, an in-browser viewer and STEP files required on release (D4); purchase orders and reordering (D57, D59); stocktake / count mode (D71); scoped MCP access for creating parts (D60); a stock-shortfall override (D55); sales, customers and invoicing (D1); supplier autofill from links; offline inventory; **tools and tool checkout**: tools as their own kind of part (a torque wrench, a crimper, a 3D printer), each one serial-tracked, checked out to a person (and maybe a run) and checked back in, with who has what, overdue returns and calibration due dates.

---

## Appendix A — Markdown exchange format (v1)

Exports are CommonMark with YAML front matter and fenced `verify` blocks. Importers SHALL accept exactly this format. The complete import rules, with guidance for converting existing procedures, are in [import-format.md](import-format.md).

````markdown
---
format: procedures/v1
kind: revision            # or: run
procedure: "Ejection Charge Prep"
revision: C
locked: 2026-10-21T19:20:00-04:00
hash: sha256:3f1c…
---

# Ejection Charge Prep — Rev C

## 1. Inspect e-match continuity

Measure continuity with the meter on the 200 Ω range.

![Meter setup](images/7a3e….jpg)

```verify
- type: number
  label: Resistance
  unit: Ω
  min: 1.0
  max: 2.5
  optional: false
- type: image
  label: Meter reading photo
  optional: false
```

### 1.1 Record lot number

```verify
- type: text
  label: Lot number
  optional: false
```

## 2. Load black powder

…
````

Run exports add, under each node, a `result` block (status, completed by/at, values with who/when, flags, skip reason), a `comments` section, and at the end `## History` (every event, chronological) and `## Post-completion submissions`.

## Appendix B — Event types (run log)

`run.created`, `run.renamed`, `run.deadline_set`, `run.assigned`, `run.unassigned`, `node.completed`, `node.skipped`, `node.undone`, `verify.checkbox_set`, `verify.number_set`, `verify.text_committed`, `verify.image_added`, `verify.image_removed`, `comment.added`, `comment.edited`, `comment.hidden`, `run.completed`, `run.inactive_set`, `event.rejected` (server-generated).

Every event: `id` (UUIDv7), `run_id`, `node_id?`, `verification_id?`, `type`, `payload`, `actor_user_id`, `device_id`, `hlc`, `wall_ms`, `tz`, `received_ms` (server), `prev_hash`, `hash`, `labels[]`.
