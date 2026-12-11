# Report a problem during a run

**Who:** team member · **How often:** weekly · **Device:** phone ·
**Requirements:** RUN-13, RUN-16, RUN-20, RUN-21, RUN-23, MAKE-07

## Starting point

Mid-run, something's wrong: a cracked part, the wrong connector in the kit, a step that can't be
done as written. The person wants it on record and wants the lead to know.

## Today

There is no **Report a problem** action. The app counts issues by itself (RUN-23): out-of-range
numbers, skipped steps, changes that arrived after completion, and scrap entered at completion. For
anything else the person has two options.

**Leave a comment on the step** (`lib/run/CommentThread.svelte`)

1. Run page (`/r/:id` → `Run.svelte`): scroll below the step card to **Additional Comments**,
   which is closed and tagged **optional**. Tap it.
2. Type in "Add a comment". Optional **📷 Take photo** or **Add photos**.
3. Tap **Comment**.

**Taps:** 3 + typing (+ photo). The comment isn't an issue: it doesn't count, isn't in the issues
list, and nobody is told. Its count shows on the closed header.

**Skip the step with a reason**

**Skip** → "Why are you skipping it?" → **Skip 2**. This does count as an issue. **Taps:** 2 +
typing.

**Seeing issues:** the **N issues** button in the progress bar opens "Issues (N)"; each line jumps
to its step. Steps with issues get a **!** in the step list, and run lists show "2 issues".

## Problems

- **New user:** nothing is named "problem" or "issue" except a counter. Comments are closed and
  labelled optional, which reads as "not important".
- **Everyone:** a real problem raised in a comment is invisible to the lead. It doesn't count, isn't
  in the issues list, and doesn't show on run lists.
- **Veteran:** skipping to get an issue on record is a workaround, and wrong when the step was in
  fact done.

## Proposed

Using the model in [navigation.md](../navigation.md). This needs a requirement change: RUN-23 would
count flagged comments as issues.

1. Step card: a **⚠ Problem** button next to the history icon.
2. It opens the comment box with **Flag as an issue** ticked, focus in the text box, and
   **📷 Take photo** beside it.
3. Type, add a photo if useful, tap **Flag**.
4. The issue counts, shows in "Issues (N)" with its text, gets **!** on the step, and shows on run
   lists and in workspace Home's **Needs attention** for the run's creator and assignees.

Plain comments stay as they are, for notes that aren't problems.

**Taps:** 2 + typing (new user and veteran) · **Veteran shortcuts:** unticking the box turns a
flag into a plain comment; Ctrl+Enter sends (exists).

## Edge cases

- **Viewer:** can't comment or flag (RUN-20); reads flagged issues.
- **Completed run:** comments and flags still allowed (RUN-21). A flag after completion counts as
  an issue but doesn't change the run's state.
- **Offline:** flags queue like comments; photos are kept on the device until there's a
  connection (OFF-07).
- **Resolving:** a lead can mark a flagged issue resolved; it stays in history (append-only, like
  comment edits).

## Changes needed

- [ ] Amend RUN-23 (and RUN-20) in `docs/requirements.md`: a comment can be flagged as an issue.
- [ ] A flag field on `comment.added` events, plus a resolve event (`crates/core`, run state and
      issue count).
- [ ] **⚠ Problem** button and **Flag as an issue** box (`Run.svelte`, `CommentThread.svelte`).
- [ ] Flagged comments in the issues dialog (`Run.svelte`, `describeIssue`) and in
      `issue_count` for run lists.
