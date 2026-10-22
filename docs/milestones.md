# Milestones

Build order for the spec in `requirements.md`. Each milestone ends with its requirement rows in §18 passing in CI (automated rows) or on the manual script (M rows).

| # | Milestone | Requirement IDs | Status |
|---|---|---|---|
| M0 | Repo skeleton: Cargo workspace, D1 schema, Worker skeleton with security headers, Svelte PWA shell, CI | SEC-02 (forbid unsafe), SEC-08, PLAT-04 | Done |
| M1 | Domain core: HLC, UUIDv7, revision letters, decimals, text limits, revision model + canonical hash, run events, reducer, ingest validation, access control, org domain matching | REV-03, REV-06, EDIT-01, EDIT-08..12, RUN-06, RUN-11..17, RUN-23, RT-01..03, RT-06, SYNC-02, SYNC-04..05, SYNC-08..11, OFF-04, ORG-01, SHR-01..02, SEC-01 | Done (logic + tests in `procedures-core`; wired into DOs in M5) |
| M2 | Auth + orgs: Google OIDC (PKCE), sessions, users, org seed, admin page and API, audit log | AUTH-*, ORG-*, SEC-05, SEC-06, SEC-10, AUD-01 | Done except quota dashboard (moved to M9 with PLAT-05) and upload/invite rate limits (land with those features in M3/M6) |
| M3 | Procedures, folders, sharing: D1-backed CRUD, grants, pending email grants, Shared with me, request-access page, search, inactive | PROC-*, SHR-*, UI-07, AUD-02 | Done (SHR-08 cache purge lands with offline caching in M7; IMG-05b share-dialog notice included) |
| M4 | Draft editor: Draft DO with yrs, Yjs client, presence, snapshots, lock dialog, revisions, verifications editor, copy/paste, import steps | EDIT-*, REV-* | Done. Not yet: drag-and-drop checked on a real phone (EDIT-03 M row) |
| M5 | Runs online: Run DO (event log in SQLite, hash chain, WebSocket hibernation, leases), run UI (guided flow, progress, issues, skip, undo), comments | RUN-*, RT-*, HIST-*, RUN-20..23 | Done online. Run state is derived on the server and pushed; the client reducer (wasm) arrives with M7 |
| M6 | Images: client compression with metadata copy, HEIC, thumbnails, R2 upload/serve, storage meter | IMG-*, SEC-07 | Done except HEIC conversion in browsers that can’t decode HEIC (iOS uploads arrive as JPEG), storage meter UI, and the exiftool fixture test (IMG-05 A row) |
| M7 | Offline: service worker, IndexedDB cache + outbox, 30-day cache + keep forever, offline runs, sync with late/post-completion handling | OFF-*, SYNC-*, AUTH-08 | Done. `crates/client` compiles `procedures-core` to wasm so offline run state matches the server's (RT-01). Not yet: the M rows (airplane-mode run on a real phone, iOS Home Screen install) |
| M8 | Export/import: Markdown + zip, round-trip, fuzzing | EXP-*, SEC-09 | |
| M9 | Hardening: a11y, perf, chaos test, quota dashboard, browser matrix, deploy | UI-*, NFR-*, PLAT-* | |

## Decisions taken while building

- **Frontend framework:** Svelte 5 (closes the §15.1 assumption).
- **Shared domain logic:** `procedures-core` is the single implementation of the run reducer. M5/M7 compile it to wasm for the client too (via `wasm-bindgen`), so client and server derive run state with the same code (RT-01).
- **Google ID token validation:** the ID token is received directly from Google's token endpoint over TLS in the code exchange, so per OIDC Core §3.1.3.7 the Worker validates `iss`, `aud`, `exp` and `email_verified` but not the JWS signature. This keeps RSA code out of the Worker bundle (PLAT-04).
- **Offline storage (M7):** API GETs are network-first with an IndexedDB copy (`web/src/lib/offline`). Changes wait in an IndexedDB outbox and are sent in creation order, photos first, in batches of ≤ 400; the server deduplicates by event id, so resending after a lost ack is safe (SYNC-02). Unsent photos are served to the page by the service worker from the same database. A 403/404 purges the saved copy (SHR-08).
- **Late offline completions:** node and run completions are validated against the run state as of the event's HLC when they arrive. If invalid they are stored as rejected and audited (SYNC-03). Already-accepted completions are never revalidated; later-arriving events that break completion criteria produce discrepancy issues instead (SYNC-10).
