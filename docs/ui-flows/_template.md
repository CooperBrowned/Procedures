# <Action, as the person would say it: "Add stock that just arrived">

**Who:** team member / lead / admin / solo · **How often:** daily / weekly / rarely ·
**Device:** phone / desktop / either · **Requirements:** IDs from `docs/requirements.md`

## Starting point

Where the person is and what they have in hand (a box of parts, a label, a link, nothing).

## Today

As built, from the code. Exact labels in **bold**, file references for each screen.

1. Home (`/` → `web/src/routes/Home.svelte`): tap **…**
2. …

**Taps:** n · **Screens:** n

## Problems

- **New user:** what they wouldn't find or wouldn't understand.
- **Veteran:** what slows them down or repeats itself.
- Anything that breaks on a phone, offline, or for a viewer.

## Proposed

Using the model in [navigation.md](../navigation.md).

1. …

**Taps:** n (new user) · n (veteran, with shortcuts)

**Veteran shortcuts:** search, scan, remembered defaults, keyboard.

## Edge cases

- **Viewer** (no edit rights): what they see instead.
- **Empty** (first time, nothing exists yet): what the empty state says and offers.
- **Offline:** what still works.
- **Phone vs desktop** differences.

## Changes needed

- [ ] Concrete change, with the file it touches.
