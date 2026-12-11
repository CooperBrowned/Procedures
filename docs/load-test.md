# Load test (INV-04)

`tests/load.test.ts`, run with `LOAD=1 npx vitest run --config tests/vitest.config.mts load` against
`wrangler dev` (local, Windows 11, 2026-12-10). It fills one workspace to the stated volumes through
the CSV import (10,000 lot-tracked parts, then more lots until there are 50,000 stock items), then
times reads and counts the SQLite rows each everyday action writes. Row counts come from the
`X-Rows-Written` header every inventory response carries.

Local timings show how the work grows with volume; Cloudflare's own machines will differ.

## Seed

| | |
|---|---|
| Lines imported | 50,000 (ten imports of 5,000) |
| Time | 33 s in all, 0.66 ms per line |
| Rows written | 950,000, **19 per line** (part, revision, IPN counter, stock item, ledger entry, history and indexes) |

## Reads at 10,000 parts and 50,000 stock items

| Read | ms |
|---|---|
| Parts list | 16 |
| Search parts by name / MPN / number | 20 / 29 / 33 |
| One part | 23 |
| A part's stock | 17 |
| Stock list (first page) | 136 |
| Stock search | 62 |
| One stock item | 23 |
| Reverse trace | 19 |
| Low stock | 25 |
| Location page (Storage) | 59 |
| Parts CSV export (10,000 rows) | 205 |
| Stock-on-hand CSV export (50,000 rows) | 799 |
| Ledger verify (every entry's hash chain) | 1,140 |

Everything a person waits on is well under the 2 s target (NFR-02). The ledger check, the slowest,
reads every entry; at 500 events a day it grows by about 180,000 entries a year.

## Rows written per action

| Action | Rows |
|---|---|
| Create a part | 13 |
| Edit a field | 7 |
| Add stock | 16 |
| Move | 16 |
| Adjust | 18 |
| Use up | 18 |
| **Average** | **14.7** |

## Against the free plan

| | |
|---|---|
| 500 ledger events a day (INV-04) | about 7,300 rows, **7%** of the 100,000 rows a day |
| CSV import | about 5,000 lines a day fit, if nothing else is written that day |

So a workspace at the stated volumes works on the free plan, but a first import of more than about
5,000 lines must be spread over days. The import dialog says so above 2,500 lines, and one import
takes at most 5,000 lines (`MAX_ROWS`).
