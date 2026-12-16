# Draft: how raw material, filament and liquids are tracked

*Status: **decided and built, 2026-12-16** (RAW-15, RAW-17, RAW-18 and STK-08 in
[requirements.md](../requirements.md) say what it does now). Kept for the parked idea at the
end.*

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

## What was decided (Cooper, 2026-12-16)

- **Filament's unit:** spools, 1 kg unless the material says otherwise; the units are
  interchangeable (spools, g, kg), and it reads `2.4 spools (2.4 kg)`. A lot-tracked spool can be
  partly used.
- **The exception:** flight-critical is chosen when the material is made (changeable until it
  has stock), and is a lot per spool.
- **Tare:** on each container (liquid, or flight-critical spool), filled in from a part-level
  default. Not on untracked filament.
- **Numbers:** entirely separate lots (`LT4`, `LT5`, `LT6`), "otherwise I feel people will try
  to add to the lots we already have".
- **Existing filament:** converted to untracked once: the spools at each place (and filing) merge
  into one, their history kept, at the weighted price; recorded as done by the app.
- **No price paid** (asked the same day): stock is worth the estimated price (STK-08).

## Parked from the same conversation (not decided)

For lot-tracked raw material (blocks, rounds, plates…), so a bin of identical pieces from two
deliveries is easy to work with while keeping lots for traceability: one row per bin for
identical pieces (opening to show the lots), Add stock offering the bin where that size already
is, Use/Cut/pick taking the oldest lot first without asking, and a bin label instead of one per
lot for whole pieces (offcuts keep theirs). The alternative raised was a per-material "don't
track deliveries" switch that merges new stock into the existing item at an averaged price.
Cooper said not to build it yet.
