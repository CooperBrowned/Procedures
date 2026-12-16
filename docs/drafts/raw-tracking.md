# Draft: how raw material, filament and liquids are tracked

*Status: **notes, 2026-12-16**, nothing built. Cooper's notes to pick up next; requirements
(RAW-02, RAW-15, RAW-17) still say every raw material is lot-tracked, which these change.*

## Cooper's notes (2026-12-16)

1. **Filament: no tracking by default.** "I don't want to say *I have 3 spools of that specific
   lot*, I want to say *I have 3 spools of PETG* and that is that", for the vast majority of the
   filament used. The exception is high-strength, flight-critical filament, which still wants
   lots.
2. **Liquids: each container is its own lot**, even when several came in the same order, because
   each is measured on its own (by weight), not counted. So adding 3 bottles of one delivery
   gives 3 lots, not one lot of 3.
3. **Tare weight.** A container's tare weight is stored as a default, and a spot check (stocktake)
   takes the **total weight** on the scale, with the app taking off the tare, to make life
   easier.

## Questions to settle first

- **Filament's unit.** "3 spools of PETG" counts spools, but filament is kept in grams today
  (RAW-17). Count spools and leave grams out? Count spools with a nominal mass per spool (1 kg),
  so a run can still use grams? Or keep grams and show "≈ 3 spools"? A partly used spool matters
  for the last two.
- **Where the exception lives.** Per material, chosen at creation (PETG: untracked; CF-nylon for
  flight parts: lots)? Most likely, since tracking mode is already per part (PART-05) and can't
  change once there's stock.
- **Where the tare lives.** On the part (one container size), on a supplier listing (the 1 gal
  can vs. the quart), or on the lot, filled in from the part's default? Probably on the lot, from
  the part or listing, changeable.
- **Filament spools.** Tare applies to them too (an empty spool weighs 150–250 g), if filament
  is weighed at all; that ties back to the unit question.
- **Liquid lots' numbers.** Separate lots of one delivery: `LT4`, `LT5`, `LT6`, each with its own
  label, or one lot with containers `LT4-1`, `LT4-2` (like raw pieces, RAW-06)? The second keeps
  "these came together" visible.

## Parked from the same conversation (not decided)

For lot-tracked raw material (blocks, rounds, plates…), so a bin of identical pieces from two
deliveries is easy to work with while keeping lots for traceability: one row per bin for
identical pieces (opening to show the lots), Add stock offering the bin where that size already
is, Use/Cut/pick taking the oldest lot first without asking, and a bin label instead of one per
lot for whole pieces (offcuts keep theirs). The alternative raised was a per-material "don't
track deliveries" switch that merges new stock into the existing item at an averaged price.
Cooper said not to build it yet.
