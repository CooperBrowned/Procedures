# Work on a run with no signal

**Who:** team member · **How often:** weekly (launch site, basement shop, field) · **Device:** phone ·
**Requirements:** OFF-01 to OFF-07, SYNC-01 to SYNC-10, RT-06, MAKE-04, MAKE-07, STK-15

## Starting point

The person is somewhere with no connection, with a run to do. What they can do depends on what the
phone saved while it was online.

## Today

**Before going out** (nothing to do, mostly)

- The app must have been opened online once on this device; the service worker then opens it
  offline (`e2e/offline.spec.ts`).
- Every procedure and run opened in the last 30 days is saved automatically, plus the latest locked
  revision of every procedure you can see (OFF-02c).
- **⋯** → **Keep offline on this device** on a procedure or run keeps it for good
  (`lib/offline/keep.svelte.ts`). On iPhone a banner asks to **Add to Home Screen** first.

**Offline**

1. The top bar shows a gray dot and **Offline**; the run bar shows **Offline**.
2. Home (`/`): **Continue where you left off** and **Assigned to me** show their last saved copies.
   Tap a run (1 tap).
3. Every step action works: complete, undo, skip, numbers, text (no edit lock offline, RT-06),
   photos (kept on the phone and uploaded later, OFF-07), comments.
4. **Part used** checks: no stock list offline. Type the serial or lot number; it's matched at
   completion (MAKE-04).
5. Starting a run works: "Run started on this device. It will sync when you're back online."
6. A badge "**3** unsynced" in the top bar opens "Waiting to sync" with **Sync now**.
7. Completing: a run with parts says "This run updates stock, so it can only be completed online."
   A run without parts completes offline and syncs later.
8. Back online, changes send by themselves while the app is open (on iPhone, only while open).

**Taps:** the same as online · Not available offline: draft editing, parts, stock, the shortage
banner.

## Problems

- **New user:** nothing says which runs are on the phone before leaving signal. An assigned run
  never opened on this device isn't saved, and fails to open at the site.
- **New user:** a run with parts can be worked all day, and only at the very end does it say it
  can't be completed here.
- **Spec vs code:** MAKE-07 says completing any run is online-only; the code allows plain runs.
- **Veteran:** **Keep offline on this device** sits in **⋯** on each item, one at a time.

## Proposed

Using the model in [navigation.md](../navigation.md).

1. While online, the app saves every open run assigned to you, without being opened first.
2. Run rows show a small "On this device" mark when the run and its procedure are saved.
3. A run with parts, opened offline, says at the top: "You can do every step offline. Completing
   it needs a connection, because it updates stock."
4. The rest is unchanged: the same screens and taps as online.

**Taps:** same as online (0 extra) · **Veteran shortcuts:** assigned runs saved automatically;
**Keep offline** stays in **⋯** for anything else.

## Edge cases

- **Viewer:** reads saved runs offline; nothing to sync.
- **Session expired while offline:** banner "Your session expired. 3 changes are waiting on this
  device until you sign in again." with **Sign in** (exists, `App.svelte`).
- **Late changes:** events made before someone else completed the run merge in, marked
  "late-synced"; ones after it are kept but not applied (SYNC-08, SYNC-09).
- **Storage full:** photos stay on the phone until there's room (banner, exists).

## Changes needed

- [ ] Save assigned open runs and their revisions while online (`lib/offline/device.svelte.ts`).
- [ ] "On this device" mark on run rows (`RunList.svelte`, using the offline cache).
- [ ] Early offline notice on runs that touch stock (`Run.svelte`).
- [ ] Settle plain-run offline completion: `Run.svelte` vs MAKE-07 / OFF-03 in `requirements.md`.
