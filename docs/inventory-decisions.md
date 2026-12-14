# Inventory: decision log (working draft)

Answers from the requirements grilling, in order. This becomes `requirements.md` v0.3+ once the grilling is done. Uncommitted working file.

## Round 1 — scope and shape (2026-12-10)

| # | Topic | Decision |
|---|---|---|
| D1 | Users | Personal + team use now. Business use (selling) is a later goal: don't design it out, don't build it in v1. |
| D2 | One app | **Integrated into Procedures** as one unified app. Long-term modules: procedures, inventory, tasking. |
| D3 | v1 modules | Parts catalogue, suppliers/manufacturers, locations & stock, barcodes/labels, BOMs, purchasing (POs + receiving). Build orders and equipment/tools: see round 2 open questions. Sales/invoicing/accounting/CRM out. |
| D4 | Stretch | CAD upload + in-browser viewer. Releasing a designed part's revision would then require a STEP file, archived with that revision. Not v1. |
| D5 | Sharing unit | **Workspaces** (e.g. "Rocket Team"), membership added manually **or via an invite link**, replacing reliance on broad org-domain sharing. Each workspace has its **own parts catalogue and its own stock**. Parts copy between workspaces via export/import. |
| D6 | Parts vs stock | Strict split: a **part** is the theoretical definition; **stock** is physical instances/quantities of it. |
| D7 | Offline | Inventory is **online-only, real-time** (like draft editing). No offline inventory in v1. Reuse the online half of the Procedures sync engine. |
| D8 | Files | No CAD or datasheet files yet. Images + thumbnails in R2 as today. |
| D9 | IPNs | Auto-generated, **immutable**. Customizable **per workspace**. Cooper's current InvenTree scheme: designed parts `27_000001_A` (3-digit subsystem "folder" code + 3-digit counter + revision letter), COTS `COTS_000001`. |
| D10 | Traceability | All built parts get a serial number and/or lot number. Guidance: SN when fewer than ~10 are made, lot when more than ~10, and lots for bought parts without their own SN. |
| D11 | Revisions | Designed parts and assemblies have revisions A, B, C…, locked = immutable, same as procedures. COTS parts have no revisions. |
| D12 | Part origin | Three cases handled gracefully, without forcing the words COTS/SRAD: designed + made in-house; designed + bought from a shop; off-the-shelf. A designed part can be both made and bought. |
| D13 | Units & materials | Parts carry measurement kind, units and weight. Materials are measured in interchangeable units (carbon twill: m² or g; epoxy: g or L), handled by material forms: bar, sheet, liquid, count, and any others needed. |

## Round 2 — loose ends, workspaces, part identity (2026-12-10)

| # | Topic | Decision |
|---|---|---|
| D14 | Builds | A **procedure "makes" a part**: completing a run produces the output part's stock (SN/lot) and consumes its input parts. No scheduling in v1. |
| D15 | Schedule (future) | Long-term goal: a schedule/Gantt where every part converges on the final assembly. So capture now: **estimated build time** for made parts, **estimated lead time** for bought parts. |
| D16 | Tools | Out of scope. Checking a tool out = moving it to another location; nothing special. |
| D17 | Obsidian | Completely independent of the vault parts library. No import, no links. |
| D18 | Workspaces hold everything | **Procedures move into workspaces** too. Procedures is **deployed with production data**: migration required. |
| D19 | Roles | Workspace **Admin / Editor / Viewer**. No stock-clerk role. |
| D20 | Invite links | Joining by link is instant. **Links can't grant Admin**; admin is granted only by another admin, by hand. Sign-up stays gated to `umd.edu` + `terpmail.umd.edu` by the deploy variable (AUTH-09 `ALLOWED_SIGNUPS`). |
| D21 | Part kinds | **Designed** (revisions) or **Catalogue** (no revisions). Designed parts have a preferred make/buy, not enforced. **Catalogue parts are always bought.** |
| D22 | IPN format | `{identifier}_{number}` plus `_{rev}` for designed parts, e.g. `27AV_0001_A`, `COTSG_0002`. **Number = one workspace-wide counter**, so the number alone is unique. When it runs out, part creation is refused. |
| D23 | IPN categories | The identifier is built from a **workspace IPN category tree** (separate from any folder structure). Arbitrary nesting; each level contributes 1–3 characters chosen by the admin (27 → L → AV = `27LAV`). Only admins edit it; a category can't be changed once a part depends on it. Part creation = cascading dropdowns. Parts can't be re-categorized. The editor shows the IPNs it will generate and the existing parts, and the app **auto-generates a "how to read an IPN" diagram** (Misumi / resistor-code style). |
| D24 | Deleting parts | Unresolved — Cooper wants to think more. Direction: admin-only, big warning, nothing actually lost (stamped, kept). |
| D25 | Tracking | Per part: **Serial / Lot / None**, with suggested defaults. |
| D26 | Units | Any unit input is converted (imperial included). **Liquids are stored and displayed by weight**, entered by weight or volume. Cutting 300 mm off a 1 m bar leaves the **same stock item at 700 mm**. Keep the list of forms short: one length form for bar/wire/filament (g/m), no powder. Form picked visually in part creation: a segmented toggle with an icon per form and a longer explanation on hover. |
| D27 | Mass & price | **Design mass** per designed part + **measured mass** per serial item. Same for price: **estimated price** per part + **actual price** per stock lot/serial. |

## Round 3 — IPN details, procedures that make parts, stock, BOMs (2026-12-10)

| # | Topic | Decision |
|---|---|---|
| D28 | Counter | One workspace-wide counter for every part. **Revisions never get a new number** (`27AV_00012_A` → `_B`). Default width **5 digits**. |
| D29 | Year stamp | The year is **not a dropdown**. An admin sets the workspace's current year; it is stamped on every new part automatically and never changes on that part. It never auto-increments. |
| D30 | Fixed-width levels | Category codes have a **fixed width per level, workspace-wide** (all level-1 codes 1 char, all level-2 codes 2 chars…), so an IPN decodes by character count. Subcategories belong to their parent: picking C (Competition) offers different children than L (Liquids). |
| D31 | Category tree = browse structure | The IPN category tree is how parts are filed and browsed. Edited only by admins, in the same screen as the IPN settings. |
| D32 | Obsolete / Void | Resolves D24. **Obsolete:** any editor, reversible, hidden from pickers. **Void:** admin only, typed IPN + reason, stamped, read-only, IPN never reused, dependents listed and badged. Void is expected mainly when an admin restructures categories. |
| D33 | Year rollover = new structure | Moving to a new year **unfreezes the category tree** for that year: new-year parts depend only on the new tree. The old year's tree is **archived read-only** so old IPNs can still be decoded and browsed against it. |
| D34 | Procedure outputs | A procedure can make **any number of different output parts** (wrap one tube, cut into two). Inputs are **derived from the BOMs of all outputs**, plus **consumables / process materials**. |
| D35 | Lock coupling | Locking a procedure requires the part revisions it references to be locked. If any of them is later superseded, the procedure shows **"makes a superseded revision"** but stays runnable. A new part revision prompts for a new procedure revision. |
| D36 | Quantity in the procedure | The procedure revision fixes **how many of each output one run makes**. Not chosen at run start. |
| D37 | Locations | A location tree exists but is optional: by default the workspace is effectively one location. Subdivide only if wanted. |
| D38 | Completing runs is online-only | **Completing a run requires the server** (changes Procedures OFF-03/SYNC-11). The server checks stock at completion; **stock can never go negative**. Steps can still be done offline. |
| D39 | Stock statuses | **OK, Damaged, Scrapped, Consumed, Installed.** No Quarantined / Needs attention. Untracked consumables (cups) just decrement, with no "consumed cup" records. Lot consumption still records where it went. Wording must make **consumed** (gone into something) vs **installed** (still separable) obvious. |
| D40 | Install / uninstall | Serialized parts go **into** an assembly as installed and can be **uninstalled**. Procedures can **install, uninstall and consume**, not just consume, and the editor makes it obvious how (e.g. a teardown procedure). |
| D41 | Reservations | None in v1. Keep the **"how many can we build?" BOM check**. |
| D42 | Labels | Normal printer today; open to buying a label printer. Exports per item: **label SVG** (QR + IPN + rev + name), **.txt** (IPN, rev, name), **QR-only SVG**, and a **thin 3D extrusion of the QR (0.1–0.2 mm) as STL/STEP** for embedding in 3D prints via the slicer. |
| D43 | BOM child revisions | **Pinned** to a specific revision, never auto-changed. A superseded child raises a flag (especially when drafting a new parent revision). **"Bump to latest"** action. |
| D44 | KiCad passives | Become **catalogue parts** (tracked). |
| D45 | Migration | Tiny (one procedure, ~2 runs, Cooper's only). Done at the end; **not a design driver**. |
| D46 | New-revision interlock | Starting a new part revision needs an explicit "are you sure" confirmation, so a new member can't create a half-finished revision mess by accident. |

## Round 4 — categories, revisions, making, purchasing, labels (2026-12-10)

| # | Topic | Decision |
|---|---|---|
| D47 | Leaves only | Parts sit only on leaf categories. "General" buckets (e.g. Liquids › General) are created by whoever sets up the tree; the app seeds none (test fixtures only). |
| D48 | One tree for both kinds | Designed and catalogue parts use **the same category tree**. Their kind is shown by a **leading kind letter** before the year (e.g. `S27LAV_00012_A` designed, `C27FA_00013` catalogue), letters set by the admin. One counter across both (D28), so `S…_00001` and `C…_00001` can never both exist. |
| D49 | Number = identity, prefix = description | The **5-digit number is the part's identity**; look-up and search work by number alone. The prefix is a fast human hint at kind, year and where it's filed. |
| D50 | Year moves with revisions | A **new revision of a designed part made in a later year gets the new year** and is re-filed in that year's tree, keeping its number (`S27LAV_00012_A` → `S28…_00012_B`). Catalogue parts need an equivalent "move to current year" (open, round 5). |
| D51 | Forks are copies | A different team wanting to use and change another team's part **copies** it (new number); revising is for the owning team's own lineage. |
| D52 | Lock is final | Admins Void, never unlock. A bad lock is fixed with a new revision. |
| D53 | Intermediate mixes | Mixtures made and used inside one procedure (propellant mix → grains) need a BOM and traceability but never sit in stock. One procedure, not mix + pour. Recommendation pending (round 5). |
| D54 | Actuals flow into completion | Measured actuals in a run (512 g epoxy used vs 500 g planned) become the default consumed amounts at completion. |
| D55 | Strict stock | Completion is refused when stock is short; fix the stock first. **No override in v1** (revisit if people stop using the app). |
| D56 | Manufacturer data | Our IPN is always the primary identifier in the UI and exports. Catalogue parts keep MPN + alternate MPNs; suppliers with SKUs and **pack sizes that work with the part's units** (a pack of 200 g resin, a 50 m roll). |
| D57 | No purchase orders | **No POs in v1** (purchasing is spread across ~3 accounting systems). Stock is simply added: quantity in any compatible unit, pack info, and **total paid → actual unit price**. The same part may be bought in different forms (by the roll, by weight…). |
| D58 | Money | USD only. No shipping/tax allocation, no labor cost. Estimated price per round-4 Q13 (supplier price, BOM roll-up, or shop quote). |
| D59 | Low stock | No reordering. Per-part **minimum quantity**, a **low-stock list**, and a **projected date** each part will hit its minimum, from a linear projection of its usage. POs + reordering are a later to-do. |
| D60 | Supplier autofill / MCP | Manual entry in v1. **Later to-do:** MCP integration so Claude can create parts, with **limited, scoped access** (not admin-equivalent). |
| D61 | QR targets | QR codes for parts, stock items/serials and locations; short URLs. Label exports as SVG/PNG/PDF sized for Brother DK rolls and Avery sheets. |
| D62 | 3D-print export | **Text only, no QR**: IPN, rev and name as a thin (0.1–0.2 mm) extrusion, at the smallest legible size; the user scales it in the slicer. STL/3MF from the browser. |

## Round 5 — IPN and mix proposals, part records, stock operations (2026-12-10)

| # | Topic | Decision |
|---|---|---|
| D63 | IPN system (final) | `{kind}{YY}{codes}_{number}[_{rev}]`, e.g. `S27LAV_00012_B`. Each revision/filing has a fixed full IPN; a part shows every IPN it has had; search finds any of them and the bare number. Setting a new year copies the tree as a start; the old tree is archived read-only; codes in the new tree are free until used. Designed parts re-file through a new revision; catalogue parts through **"Re-file to current year"** (same number, old IPN kept as alias). QR codes point at records, so labels never break. Decoder diagram drawn per year. Resolves D24/D48–D50. |
| D64 | Mix parts | A designed part flagged **Mix** never holds stock. Its BOM is a **recipe per unit amount** (per kg). A product's BOM uses the mix; the procedure's inputs expand it into its ingredients. Completion creates a **batch record** (batch no., amount mixed/used, waste, input lots, measurements), and outputs link to it for traceability. Resolves D53. |
| D65 | Two-part resins | Not a Mix: resin and hardener are just two consumables. |
| D66 | Actual-to-input links | A number verification can be linked to an input line; its measured value becomes the consumed amount at completion (D54). |
| D67 | Parameters | Name/value/unit parameters on any part; **per-category templates** set by admins; searchable and filterable. In v1. |
| D68 | What locks | Locking a designed revision freezes **BOM, design mass, parameters, description, photos, unit/form**. Editable with history: suppliers, estimated price, min qty, make/buy, lead/build time, notes. Catalogue parts: all editable with history. |
| D69 | Editing parts | **Live, real-time field editing** for everyone on the page, like the sync engine, behind an explicit **Edit mode toggle** (top right) so nothing changes by accident. |
| D70 | Manual stock ops | Editors: Add, Move, Adjust (reason), Split, Mark damaged/scrapped, Use up (reason), Install/Uninstall. Every op is an event; nothing goes negative. Procedures are preferred, not required. |
| D71 | Stocktake | Later, not v1. |
| D72 | SN / lot format | **Fixed** formats: serials per part number, **not restarting on a new revision**, shown as `… · SN 004`; lots `L0007` per part; supplier lot/SN kept alongside. The UI explains that serials continue across revisions. |
| D73 | Workspace boundaries | Procedures reference parts only in their own workspace. Item-level shares of a procedure to outsiders still work; outsiders see part names/IPNs but can't open parts. |
| D74 | Copying parts | Part bundle export (zip: JSON + photos, optionally with its BOM's parts). Import gives new numbers and asks for a category per part; catalogue parts matched by MPN are reused; copies record their origin. Same path for same-workspace copies (D51). |

## Round 6 — history, exports, admin, the spec (2026-12-10)

| # | Topic | Decision |
|---|---|---|
| D75 | Tamper evidence | Stock operations **and part changes** are append-only, hash-chained events, like runs. |
| D76 | Tracing | Where-used, genealogy (serial → contents tree) and reverse trace (lot → everything it went into), v1. |
| D77 | Exports / imports | CSV exports (parts, stock with value, BOMs flat/indented with cost & mass, history). CSV import with column mapping for parts + opening stock; KiCad preset. **One-time InvenTree migration** must work; no ongoing compatibility. |
| D78 | Workspace admin | Anyone signed in can create a workspace (becomes admin). Archive, never delete. Last admin can't leave. System admins see workspaces only for quota. |
| D79 | Unit display | Canonical metric; per-user option to add imperial in brackets. |
| D80 | Search & scan | One search box over procedures, parts, stock (name, any IPN, bare number, MPN, SKU, parameters) + scan button with a bundled decoder. May change later. |
| D81 | Photos | On parts (frozen with the revision) and stock items; same compression/metadata/cap rules as runs. |
| D82 | Limits | Category depth 6, codes 1–3 chars, 50 parameters/part, 500 BOM lines/revision, BOM depth 16, 20 outputs/procedure. [ASSUMED] |
| D83 | Spec structure | One `requirements.md` v0.3 with new sections WS, PART, IPN, BOM, STK, MAKE, LBL, TRC; marked amendments to SHR/ORG/OFF/SYNC/EDIT; a Later list. |
| D84 | Name | Keep **Procedures**. |

## Round 7 — team first (2026-12-11)

| # | Topic | Decision |
|---|---|---|
| D85 | Personal workspaces | Made only on request (WS-03 amended). Most people use the app with a team and arrive through an invite link; they should land in that team's workspace and never get, or accidentally make, a personal one. |
| D86 | UI decisions | Every UI decision passes one test: easy for a new user, not annoying to a veteran. Navigation is designed from mapped task flows (`docs/ui-flows/`), one document per action. |

## Round 8 — category beside the number (2026-12-13)

| # | Topic | Decision |
|---|---|---|
| D87 | Category is a field, not part of the number | The IPN is `{kind}_{number}[_{rev}]` (`S00012B`, `C00013`) and never changes. The category is a separate field written beside it, `S00012B · 27LAV` (year + codes). **Change category…** moves a part to any leaf of the current year's tree: same number, recorded in history, new labels offered (old ones still scan). Category codes, names and widths are always editable; a category with parts can't be removed or gain sub-categories. Starting a new revision keeps the part's category. Existing parts were renumbered once; old IPNs stay as former IPNs and still find the part. Reason: we already don't re-use the sequential number, so categories can change without changing the part number. Replaces the year-and-codes-in-the-number parts of D23, D33, D48–D50 and D63 (frozen codes, re-filing by new revision or "Re-file to current year", a new IPN per filing). |
| D88 | No underscores (v0.3) | `S00012B`, `C00013`, `P00001A RN3`: the underscores made numbers wider without helping reading (letters and fixed-width digits already separate). Old forms are kept as former IPNs and still decode. Procedures are numbered from the same counter (`P`), runs as `P00001A RN3` like stock's `SN4`. |
