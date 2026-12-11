# First-instinct UI review (2026-12-11)

Cooper's rule, from the image-upload miss: screenshot every state on desktop and phone, and under
each say who is there, what they are trying to do, and what they would try first, next and last,
and whether each of those works.

**How it was done.** `AUDIT=1 npx playwright test --config e2e/playwright.config.ts --project=chromium-desktop --project=chromium-phone audit`
seeds a realistic workspace (categories, parts, a BOM, stock, a procedure with checks, a run) and
takes 40 states on each device into `ui-audit-shots/` (not committed; run it to see the pictures
the notes link to). Four reviewers who hadn't seen the code each took ten states, judging only from
the screenshots.

## What was fixed

| Finding | State | Fix |
|---|---|---|
| A refused lock showed only as a fading toast: `part check "" needs an input to pick for` | 12 | Stays on screen; names the step ("Step 2 “Spot-weld the pack”: choose which part its Part used check is for.") with **Go to step 2** |
| The step preview drew a Part used check as a photo check | 10 | Its own preview, explaining what the runner picks |
| Unnamed checks showed as "Untitled", and "To complete: a required verification" didn't say which | 10, 13, 16 | They're called by their type ("Number", "Part used") everywhere; the label box's example matches the type |
| Lock Rev A was the loud button on an empty draft | 07 | Not primary until there's a step |
| List cards had no padding (Members, Search results, Admin, …) | 34, 35 | Fixed in the shared style (`.list` overrode `.card`) |
| "Avery Lee(you)", "pack· uses", "pack ·Started" | 09, 18, 35 | Spaces |
| The run's title was cut to "Build a battery pack Re…" on phones, losing "Run 1" | 16 | Wraps to two lines |
| The part-number diagram ran off the phone's edge with no hint | 27 | "Swipe it sideways, or download it" |
| New part: nothing said what Designed vs Catalogue means (titles don't show on a phone) | 23 | A line under the choice |
| BOM total of $0.00 / 0 g when nothing is priced | 24 | "—" |
| Part edits save silently | 26 | "Changes save as you go · saved" beside Done editing |
| Use stock: the Unit box looked empty and required | 31 | Filled in; a select (ea / g by weight) for counted parts; "Reason (what it was for)" |
| Low stock made you subtract to know what to buy; repeated its heading | 33 | "**10 short** · 40 available · minimum 50" |
| Home: "1 part is low on stock" | 19 | Names it when there are one or two |
| Workspace settings sat low in a narrow column like the sign-in page | 36 | Normal page position |
| Account menu: "Settings" was ambiguous and the phone showed no account | 37, 39 | "Account settings", with your email under it |
| "Show inactive" stretched full width and looked like a text box | 34 | Sized to its text |
| "Create a personal workspace" line spacing on phones | 40 | Inline links keep their tap size without spreading the lines |
| Locations: "Add location inside" didn't say inside what | 32 | "Add location in Storage" |
| Start run: "✓ Stock for 2 runs" | 15 | "✓ Enough stock for 2 runs" |
| Procedure page: "Start one from a locked revision" under a Start run button | 14 | "Start run (above) begins one." |
| Welcome: a new member could make an empty copy of their team | 03 | A note under Create: only if your team isn't here yet |

## Still open (for Cooper to weigh)

- **Search doesn't find locations, or stock by its location** ("battery" misses "Battery cabinet"). It's the
  "where is it?" question; worth adding as its own change.
- **The parts list shows no stock count**, so "do we have it?" takes a tap. Needs the list endpoint to return on-hand totals.
- **Runs are a pill inside Procedures**, not a tab of their own; for most members running is the daily job.
  Kept as decided in navigation.md, but this review argues for a Runs tab.
- **The Parts panel in the editor** shows Makes / Also uses / Installs / Removes at once; Installs and
  Removes could fold under "Repairs and teardowns".
- **Part used → Choose a part** is a dead end until the part is in the Parts panel; the picker could search
  the library and add it there.
- Smaller: the phone editor's sticky bar over the preview's Complete button, the role defaults differing
  between email adds (Editor) and invite links (Viewer), "year 26" wording on Parts, an unlabelled ± button,
  and the translucent header showing text behind it.

## The notes



### 01 signed-out
![](../../ui-audit-shots/01-signed-out-desktop.jpg) ![](../../ui-audit-shots/01-signed-out-phone.jpg)
**Who and why:** A new member who tapped the invite link or was told "go to the procedures site". They want to get in.
**Instincts:** "I want to get in. First I'd tap the big blue **Sign in with Google** (works, it's the only real action and it's above the fold on both)."
**Verdict:** ✅ works. One small thing: on the phone the header shows a bare green dot with no "Online" label, so it just looks like a stray dot. The desktop has the label.

### 02 signin-refused
![](../../ui-audit-shots/02-signin-refused-desktop.jpg) ![](../../ui-audit-shots/02-signin-refused-phone.jpg)
**Who and why:** A new member who signed in with their personal Gmail. They want to know what went wrong and get in.
**Instincts:** "I want to get in. First I'd read the box. It says 'that one isn't on the list' and 'use your school or team Google account', but it doesn't say which account I just used or which addresses are allowed (is it @umd.edu? @terpmail.umd.edu?). Next I'd tap **Sign in with another account** (probably works, but if Google silently picks the same signed-in account again I'm stuck in a loop; I can't tell from here). Last I'd text the lead, because there's no contact or 'ask for access' option."
**Verdict:** ⚠️ friction. The message is clear and calm, but it doesn't name the refused account or the allowed domain.

### 03 welcome-no-workspace
![](../../ui-audit-shots/03-welcome-no-workspace-desktop.jpg) ![](../../ui-audit-shots/03-welcome-no-workspace-phone.jpg)
**Who and why:** (a) A new member who signed in without going through the invite link and wants to reach the team. (b) A lead starting the team's workspace.
**Instincts:**
- (a) "I want to get into the rocket team. First I'd look for the team's name. It isn't here; it only says 'not in a workspace yet'. Next I'd see **Create a workspace for a team**, a big tappable button that reads like 'join/set up my team', and tap it (wrong thing: I'd end up making a second, empty 'Rocket team'). The invite box only helps if I can dig the link out of Slack or email and paste it."
- (b) "I want to set up our team. I tap **Create a workspace for a team** (works)."
- Phone only: "What's the scan icon in the header for? Does it scan an invite QR?" It has no label, and the desktop doesn't have it.
**Verdict:** ⚠️ friction. A new member is one tap away from creating a duplicate team workspace instead of joining the real one.

### 04 home-new-workspace
![](../../ui-audit-shots/04-home-new-workspace-desktop.jpg) ![](../../ui-audit-shots/04-home-new-workspace-phone.jpg)
**Who and why:** A lead who just created "Rocket team". Their jobs: write the first procedure, set up parts, invite people.
**Instincts:** "I want to write our first procedure. First my eye goes to the giant blue **Scan a label** bar (fails: there's nothing to scan yet; we have no parts or labels, and on a desktop I have no camera). Next I'd find **Write your first procedure** in Get started (works). For inviting people, **Invite your team** is right there (works)."
**Verdict:** ⚠️ friction. The loudest thing on an empty workspace's home is an action that can't do anything yet, and on desktop it's a full-width bar.

### 05 procedures-tab
![](../../ui-audit-shots/05-procedures-tab-desktop.jpg) ![](../../ui-audit-shots/05-procedures-tab-phone.jpg)
**Who and why:** (a) A veteran who wants to write a new procedure. (b) A member told "go run the battery procedure". (c) Anyone looking for an existing procedure.
**Instincts:**
- (a) "I tap **New procedure** (works)."
- (b) "I want to run something. First I'd look for 'Run' in the bottom bar or top nav. It isn't there. Next I'd tap the **Runs** pill (probably shows past runs, not a way to start one). Last I'd open Avionics and hunt for the procedure." Starting a run isn't visible from here.
- (c) "There's no filter on this list; I'd use the global magnifier."
- "**Show inactive**: inactive what? Archived procedures? Old revisions?"
**Verdict:** ⚠️ friction. Runs is a secondary pill inside Procedures, even though running a procedure is most members' main job, and "Show inactive" is vague.

### 06 new-procedure-dialog
![](../../ui-audit-shots/06-new-procedure-dialog-desktop.jpg) ![](../../ui-audit-shots/06-new-procedure-dialog-phone.jpg)
**Who and why:** Anyone creating a procedure. They want to name it and start writing.
**Instincts:** "I type the title and press **Create** (works). If I want it in Avionics, I tap **Change** next to 'In: Rocket team' (works, it's visible)."
**Verdict:** ✅ works. On the phone, whether the keyboard covers Create isn't visible here.

### 07 editor-empty
![](../../ui-audit-shots/07-editor-empty-desktop.jpg) ![](../../ui-audit-shots/07-editor-empty-phone.jpg)
**Who and why:** The author, just after Create. They want to start writing steps, and some will have the procedure already written in a Google Doc.
**Instincts:**
- "I want to add my first step. First my eye goes to the blue **Lock Rev A**, the only primary button on the page. A new member reads 'Lock' as 'save' and would click it on an empty procedure (the wrong thing, and per the brief a locked revision can't change). Next I'd find **+ Add step** (works on both)."
- "I already have this written in a doc and want to paste it in. On the phone there's a **Paste** button (works). On desktop there's no Paste button anywhere visible (fails), so I'd click Add step and paste the whole doc into one step's text box."
- "**Rev A · Draft** dropdown plus a separate **Draft** badge: why does it say Draft twice?"
- "'Parts: This procedure doesn't make or use stock.' I don't know what 'make stock' means yet."
**Verdict:** ⚠️ friction. The primary emphasis is on Lock instead of Add step, and desktop is missing the Paste that the phone has.

### 08 editor-step
![](../../ui-audit-shots/08-editor-step-desktop.jpg) ![](../../ui-audit-shots/08-editor-step-phone.jpg)
**Who and why:** The author filling in step 2, "Spot-weld the pack". Jobs: write instructions, add photos, add a check that records which part was used.
**Instincts:**
- "I want to put a photo of the weld pattern in. First I'd drag it onto the step or Ctrl+V it. The hint 'or paste or drop pictures anywhere in this step' says that works. Next I'd use **+ Image**." This is the owner's original complaint, and it now looks covered. I can't tell from here whether + Image accepts several files at once.
- "I want the runner to record which cell they used. I picked **Part used** and tap **Choose a part…** expecting to search our parts (fails: the small grey text says to add parts in Parts 'top of the page' first, so I have to scroll up, expand a collapsed panel, add the part, then scroll back and find this check again)."
- "The second box says 'What to record, e.g. Resistan…'. That's cut off on desktop, and 'Resistance' makes no sense for a part-used check. What am I supposed to type here?"
- "I want a substep. On the phone there's **+ Substep in 1**. On desktop I see no substep control (I'd try the step's ⋯)."
- Phone: the sticky **Add step / Paste / undo** bar sits over the bottom of step 2 where **+ Add verification…** should be. (In this full-page capture the sticky header also shows up mid-page. That part is a capture artifact, so I'm not counting it, but check the sticky footer with a real scroll.)
**Verdict:** ⚠️ friction. Images are fine, but the Part used check sends you away to another panel, and its placeholder is wrong and truncated.

### 09 editor-makes-panel
![](../../ui-audit-shots/09-editor-makes-panel-desktop.jpg) ![](../../ui-audit-shots/09-editor-makes-panel-phone.jpg)
**Who and why:** The author who expanded Parts to say "this builds a Battery pack" so the Part used check can pick from it.
**Instincts:**
- "I want to say this makes a battery pack. I type it in **Add something it makes** (works, it's listed as 'Battery pack S26EPW_00003_A' with qty 1)."
- "Then I see four boxes at once: Makes / Also uses / Installs / Removes, with 'BOM', 'MPN' and 'serial-numbered' in the help text. As a new member I don't know which one the 18650 cells go in. And the cells already appear under 'Each run uses' without my adding them. Where did those come from?" (Presumably the pack's BOM, but nothing says so.)
- "Back in step 2, a red error says 'Choose which part this check picks stock for.' I hadn't touched it yet; it feels like I did something wrong."
- Phone: "In 'Each run uses', what do '4 ea' and '10 ea' mean?" The Qty and In stock headers disappear on the phone layout. The placeholders are cut off ("Add something it makes: name, part", "Add a part it removes: name, part nu"), and the sticky Add step bar floats across the middle of the Parts panel.
- Small typo in the collapsed summary: "Makes Battery pack· uses 2 parts" is missing a space before "uses", and the dot is jammed against "pack".
**Verdict:** ⚠️ friction. It works for a veteran, but for a new member it's a jargon-heavy wall of four inputs, and the phone table loses its meaning.

### 10 editor-preview
![](../../ui-audit-shots/10-editor-preview-desktop.jpg) ![](../../ui-audit-shots/10-editor-preview-phone.jpg)
**Who and why:** The author checking what the runner will see for step 2 before locking.
**Instincts:**
- "I want to see what the person running this sees. I tap **Preview** on the step (works, with a clear 'nothing here is saved' note)."
- "It shows a check called **Untitled \*** with **Take photo / Add photos**. But I added a *Part used* check, not a photo check (fails: the preview doesn't match what I wrote, or the check's type changed without my noticing). And 'Untitled' is what the runner will see, because nothing in the editor told me the 'What to record' label was needed."
- "There's also a **Preview run** button at the top. Is that different from this Preview tab?"
- Phone: "I want to press Complete to try it. The sticky **Add step / Paste / undo** bar covers the bottom of the preview card where 'To complete…' and the Complete button are." Those authoring buttons don't belong in preview mode. The translucent sticky header also lets the content behind it show through ("6 ea", "40 ea" ghosting behind the back arrow; faint text behind the desktop header too).
**Verdict:** ❌ fails. The preview renders a Part used check as an untitled photo check, so the author would lock a procedure believing it asks for something it doesn't.

#### Findings
- [severity: high] 10 editor-preview (both): the Part used check from 08/09 previews as "Untitled *" with Take photo / Add photos, so the preview doesn't show what the runner will get → render the real check type (a part/stock picker) in preview, and show its label. If the label is blank, fall back to the type name ("Part used"), not "Untitled".
- [severity: high] 07 editor-empty (both): **Lock Rev A** is the only primary-blue button, even on an empty draft, and a new member reads it as Save → make **+ Add step** the primary button until there's content, show Lock as secondary (or disable it with "Add a step first" when there are 0 steps), and confirm before locking ("Locking makes Rev A read-only").
- [severity: high] 03 welcome-no-workspace (both): a new member who didn't use the invite link sees **Create a workspace for a team** as the obvious button and makes a duplicate empty team → put "Ask your lead for an invite link" first, and move create-workspace behind a quieter link with a warning ("Only if your team isn't on Procedures yet").
- [severity: medium] 08 editor-step (both): with **Part used**, "Choose a part…" is a dead end until parts are added in the collapsed Parts panel at the top, so the author has to scroll away and back → let the picker search the parts library directly and add the chosen part to Parts automatically (or at least make "Parts (top of the page)" a link that opens and scrolls to the panel).
- [severity: medium] 08/09 editor-step (desktop): the 'What to record' placeholder is truncated ("e.g. Resistan") and wrong for a Part used check → widen the field or shorten the text, and use a placeholder that matches the type (e.g. "Label, e.g. Cell lot used").
- [severity: medium] 07/08 editor (desktop): the phone has **Paste** and **+ Substep in N**, but desktop shows neither → give desktop the same Paste (import steps from text) button and a visible "+ Substep" control on the selected step.
- [severity: medium] 08/09/10 editor (phone): the sticky Add step / Paste / undo bar covers content: + Add verification in 08, the Parts inputs in 09, and the preview's Complete button in 10 → hide the bar in Preview, add bottom padding equal to its height so the last content can scroll clear, and check with a real scroll, not a full-page capture.
- [severity: medium] 05 procedures-tab (both): starting or finding a run is buried in a small **Runs** pill inside Procedures, and there's no Run entry in the bottom bar → give runs a top-level place (a bottom-bar item or a "Start a run" action on Home/Procedures), since running is most members' daily job.
- [severity: medium] 09 editor-makes-panel (both): Makes / Also uses / Installs / Removes all show at once, with BOM / MPN / serial-numbered jargon, and "Each run uses" appears with no source → show only "Makes" and "Uses" by default and tuck Installs/Removes behind "More (repairs/teardowns)", label the table "From Battery pack's parts list", and spell out MPN ("manufacturer part number").
- [severity: medium] 09 editor-makes-panel (phone): the "Each run uses" rows lose their Qty / In stock headers, so they read as "4 ea   10 ea" → label inline ("Needs 4 · 10 in stock").
- [severity: medium] 02 signin-refused (both): the message doesn't say which account was refused or which domain is allowed → show "You signed in as x@gmail.com. This team accepts @umd.edu / @terpmail.umd.edu", and make the button force Google's account chooser.
- [severity: low] 04 home-new-workspace (both): a full-width blue **Scan a label** is the top action in an empty workspace, and on desktop → make Get started the hero until there are parts, and make Scan secondary on desktop.
- [severity: low] 09 editor-makes-panel (both): the red "Choose which part this check picks stock for." error shows before the author has touched the field → show it only on Lock or after the field loses focus.
- [severity: low] 07 editor (both): "Draft" appears twice (the "Rev A · Draft" dropdown plus a "Draft" badge) → drop the badge. 'doesn't make or use stock' is jargon on day one → "No parts linked yet. Add what this builds or uses."
- [severity: low] 05 procedures-tab (both): **Show inactive** is unclear → say "Show archived" (or whatever it actually hides).
- [severity: low] 10 editor-preview (both): the per-step **Preview** tab and the page-level **Preview run** are two similar-looking concepts → rename the tab to "Try this step", or point the note at "Preview run" for the whole procedure.
- [severity: low] 09 editor-makes-panel (both): typo in the Parts summary, "Battery pack· uses 2 parts" → "Battery pack · uses 2 parts".
- [severity: low] 09 editor-makes-panel (phone): placeholders are truncated ("name, part nu") → shorten them to "Search parts…".
- [severity: low] 01/02 (phone), 03/07/10 (phone header): the status dot has no label, the header scan icon has no label, and in the editor header the dot butts against the workspace pill with the profile icon close to the right edge → add a short "Online" label (or drop the dot when online), label or tooltip the scan icon, and give the editor header more room (e.g. move search into a menu).
- [severity: low] 10 editor-preview (both): the translucent sticky header lets the content behind it show through ("6 ea / 40 ea" ghosting) → make the header opaque or blur its background more strongly.

### 11 lock-dialog
![](../../ui-audit-shots/11-lock-dialog-desktop.jpg) ![](../../ui-audit-shots/11-lock-dialog-phone.jpg)
**Who and why:** The procedure's author (often a lead, sometimes a newer member) has finished writing Rev A and wants to freeze it so the team can run it.
**Instincts:** "I want to lock Rev A. First I'd tap the pink Lock Rev A button. It's disabled, but the pink makes that clear enough, and the checkbox sits right above it. Next I'd tick 'I understand…', then tap Lock Rev A (works)." The copy is plain and the consequence ("frozen forever… changes need a new revision") is spelled out. The dialog doesn't tell me whether the procedure has problems (for example untitled checks, see 13/16) before I commit forever. I only find out after the lock is refused (12), or not at all.
**Verdict:** ✅ works. The confirm-by-checkbox is right for an irreversible action. Phone: the bottom sheet stops short of the screen edge, and a strip of the page (part of a blue button) shows below Cancel.

### 12 lock-refused
![](../../ui-audit-shots/12-lock-refused-desktop.jpg) ![](../../ui-audit-shots/12-lock-refused-phone.jpg)
**Who and why:** The same author. The lock was refused, and they want to fix the problem and lock again.
**Instincts:** "I want to fix what's blocking the lock. First I'd read the red notice ('Step 2 "Spot-weld the pack": choose which part its Part used check is for'). Next I'd look for step 2, but all I can see is the Parts section (Makes / Also uses / Installs / Removes / Build time…). The steps are a long scroll below, so I scroll and hunt (works, slowly). Then I'd have to work out where inside step 2's Part used check the 'which part' picker is. Last I'd tap Lock Rev A again and hope." The notice has no 'Go to step 2' link, and nothing on screen highlights the faulty check. Phone: the sticky bottom bar (Add step / Paste / undo / redo) covers content. 'Paste' on its own doesn't say what it pastes (steps? an image?). The 'Rev A · Draft' dropdown and the separate 'Draft' badge say the same thing twice.
**Verdict:** ⚠️ friction. The message now names the step, but the user still has to scroll and search for it by hand.

### 13 revision-locked
![](../../ui-audit-shots/13-revision-locked-desktop.jpg) ![](../../ui-audit-shots/13-revision-locked-phone.jpg)
**Who and why:** The author, just after locking. They want to (1) confirm it worked, (2) start the first run, or (3) understand how to change it now.
**Instincts:** "I want to check it locked. First I'd see the 'Locked' badge and the 'Rev A is locked' toast (works). I want to run it: the blue Start run button is right there (works). I want to fix a typo: the blue notice says 'Start a new revision' (works)." What I *would* notice is that both checks are called **'Untitled'** ('Untitled · Number', 'Untitled · Part used'). The revision is now frozen forever with unnamed checks, and the lock never warned me. The circle bullets under step 1 ('Wear gloves', 'Use the bench meter') look like unchecked radio buttons. 'Fingerprint 7f389eb02ba8' is jargon to a new member. Phone: scrolled content shows through/under the sticky header (a ghost 'Rev A' behind the back arrow, 'Locked Dec 11…' cut in half), and the toast covers step 1's check.
**Verdict:** ⚠️ friction. The page itself works, but it reveals that lock lets unnamed checks through.

### 14 procedure-page
![](../../ui-audit-shots/14-procedure-page-desktop.jpg) ![](../../ui-audit-shots/14-procedure-page-phone.jpg)
**Who and why:** A member landing on a procedure from the list. They want to (1) start a run, (2) read the steps before doing them, or (3) edit it.
**Instincts:** "I want to start a run: Start run, top left on the phone (works). I want to read the steps first: there are no steps on this page. I'd scroll, find nothing, then guess that the 'Rev A' card holds them and tap the chevron (works on the second try). I want to edit: I'd tap Edit, but it's a locked revision, so I don't know whether Edit makes a new revision or fails." The empty Runs list says 'No runs yet. Start one from a locked revision.' That suggests I have to go into a revision, while the Start run button is right above. Five filter controls sit over an empty list. Phone: the filter row is cut off at the right edge ('An…').
**Verdict:** ⚠️ friction. Reading what the procedure says takes an extra tap, and the empty-state text contradicts the main button.

### 15 start-run-dialog
![](../../ui-audit-shots/15-start-run-dialog-desktop.jpg) ![](../../ui-audit-shots/15-start-run-dialog-phone.jpg)
**Who and why:** Anyone about to do the work. They want to start a run quickly.
**Instincts:** "I want to start. First I'd tap Start run (works). The run name is previewed and numbered for me, and the extras are tucked under 'More options'." '✓ Stock for 2 runs.' reads oddly: does it mean there's enough stock for two runs, or that this run makes two? A new member wouldn't know.
**Verdict:** ✅ works. A short, fast default path.

### 16 run-start
![](../../ui-audit-shots/16-run-start-desktop.jpg) ![](../../ui-audit-shots/16-run-start-phone.jpg)
**Who and why:** A member on the shop floor (most likely on a phone, gloves on) doing step 1 of the run. They want to record the measurement and move on.
**Instincts:** "I want to record the cell check. First I'd read 'Measure each cell. Reject any below 3.6 V.' Next I'd look at the field: it's labelled **'Untitled'**, has no unit, and there's one box although I'm told to measure *each* cell. Do I type the lowest voltage? The first cell? (fails: I have to guess what to type). Then there's a '±' button: does it make the number negative? Add a tolerance? I'd tap it to find out. Last I'd look at the bottom bar: 'To complete: a required verification'. Which verification? The greyed Complete button doesn't say what's missing, so I might hit the bright yellow Skip instead." Phone: the title is cut to 'Build a battery pack Re…', which hides 'Run 1', the part that tells runs apart. The 'Open' badge is clipped on the right. The history icon has no label.
**Verdict:** ❌ fails for a new member. They can't tell what value to enter, and that is the whole point of the step.

### 17 run-start-full
![](../../ui-audit-shots/17-run-start-full-desktop.jpg) ![](../../ui-audit-shots/17-run-start-full-phone.jpg)
**Who and why:** The same as 16 (full-page capture of the same screen).
**Instincts:** The same as 16. The page fits on one screen, so the full-page shot shows nothing new below. Phone: the full-page shot is wider than the header (a ~10 px white strip down the right edge, past the header's edge). That suggests something overflows horizontally, so the page would wobble sideways under a thumb.
**Verdict:** ❌ fails (same as 16), plus a possible horizontal overflow on the phone.

### 18 runs-view
![](../../ui-audit-shots/18-runs-view-desktop.jpg) ![](../../ui-audit-shots/18-runs-view-phone.jpg)
**Who and why:** A veteran checking what's in progress, or a member looking for the run they were assigned. They want to find a run and open it.
**Instincts:** "I want to get back to my run. First I'd tap Procedures in the nav, then the Runs toggle (works). The run is listed with its progress, and I tap it (works)." The filter defaults to 'Assigned to anyone'; as a veteran I'd want 'Assigned to me' every time. Phone: the Procedures/Runs toggle, the Open/Completed toggle, the assignee dropdown, Overdue and With issues stack into four rows that fill the top ~40% of the screen above a single result. The row subtitle repeats 'Build a battery pack' (already in the title) and is missing a space ('pack ·Started').
**Verdict:** ⚠️ friction (low). It works, but the filters are heavy on the phone and the default assignee filter isn't the useful one.

### 19 home-populated
![](../../ui-audit-shots/19-home-populated-desktop.jpg) ![](../../ui-audit-shots/19-home-populated-phone.jpg)
**Who and why:** Anyone opening the app. They want to (1) resume their run, (2) scan a part/bin label, or (3) see what needs doing.
**Instincts:** "I want to resume my run: 'Continue where you left off' → tap it (works). I want to scan: the big blue Scan a label (works). I want to know what's low: '1 part is low on stock' (I tap it to find out *which* part, works with one extra tap)." There's no 'Start a run' or 'New procedure' shortcut here; I'd go through the Procedures tab. 'Get started' only offers 'Invite your team', which is the owner's job, not a new member's.
**Verdict:** ✅ works. The main jobs are one tap away. The low-stock line could name the part.

### 20 parts-tab
![](../../ui-audit-shots/20-parts-tab-desktop.jpg) ![](../../ui-audit-shots/20-parts-tab-phone.jpg)
**Who and why:** A member checking a part. They want to (1) find a part and see whether we have it, (2) browse by category, or (3) add a new part.
**Instincts:** "I want to know if we have 18650 cells. First I'd type in the search box (focused on desktop, works). Next I'd look at the result for a quantity. There isn't one: the list shows the name, part number and category but no stock or low-stock flag (fails here: I have to open the part or go to Stock). I want to browse: Electrical / Structures (works). I want to add one: New part (works)." The subtitle says '5 categories · year 26', but only 2 categories are shown, and 'year 26' means nothing to a new member. Every part has the same '#' icon, so nothing tells catalogue parts from designed ones except the cryptic S26…/C26… prefixes. 'Filters' has a '>' chevron that reads like navigation rather than an expander.
**Verdict:** ⚠️ friction. Searching works, but the question people actually ask ('do we have it?') isn't answered in the list.

#### Findings
- [severity: high] 16/17 run-start (both): the number check is labelled 'Untitled', has no unit, and has one box for 'measure each cell'. A '±' button with no explanation and 'To complete: a required verification' leave a new member guessing what to type, or reaching for Skip → refuse to lock a revision with untitled checks (and show the problem in the lock dialog, 11). Show the unit (V) and any limit next to the input. Change the bottom hint to name the field ('Enter Cell voltage to complete'). Give '±' a text label or tooltip ('Make negative').
- [severity: high] 13 revision-locked (both): Rev A locked with both checks still 'Untitled', so the problem is now permanent → add 'every check has a name' to lock validation, next to the existing part-pick check.
- [severity: medium] 12 lock-refused (both): the notice names step 2, but the step is far below the long Parts section with no link → make the step name in the notice a link that scrolls to step 2, opens it, and outlines the Part used check in red. Keep the outline until it's fixed.
- [severity: medium] 14 procedure-page (both): you can't read the steps without tapping into 'Rev A', and the empty Runs text ('Start one from a locked revision') contradicts the Start run button above it → show the latest locked revision's steps (or a 'View steps' button) on this page. Change the empty text to 'No runs yet. Tap Start run to begin.' and hide the run filters while there are no runs.
- [severity: medium] 20 parts-tab (both): the parts list shows no stock, so 'do we have it?' takes another tap or tab → add an on-hand quantity (and a low-stock badge) on the right of each row.
- [severity: medium] 16 run-start (phone): the title is truncated to 'Build a battery pack Re…', which loses 'Run 1'. The 'Open' badge is clipped → let the title wrap to two lines, or show 'Run 1 · Rev A' as its own line under a shorter procedure name.
- [severity: low] 17 run-start-full (phone): the full-page capture is ~10 px wider than the header, which suggests horizontal overflow → find the overflowing element (likely the bottom action bar or the run card) and clamp it to 100% width.
- [severity: low] 18 runs-view (phone): four rows of toggles and filters push the single result halfway down. The assignee filter defaults to 'anyone' → collapse Overdue/With issues into a Filters button like Parts has, and default to 'Assigned to me' when the user has assigned runs. Fix 'pack ·Started' spacing and drop the repeated procedure name from the subtitle.
- [severity: low] 20 parts-tab (both): '5 categories · year 26' doesn't match the 2 categories shown, and 'year 26' is jargon. The identical '#' icons and the S26/C26 prefixes don't say designed vs catalogue → say '2 categories, 5 sub-categories' (or drop the line), explain the year ('Part numbers for 2026'), and use different icons or a 'Designed'/'Bought' tag.
- [severity: low] 13 revision-locked (phone): scrolled content shows through/under the sticky header (ghost 'Rev A', half-cut 'Locked Dec 11…'). The success toast covers the step 1 check → give the header a solid background and enough top offset, and place the toast above the bottom safe area clear of the content (or auto-dismiss it quickly).
- [severity: low] 13 revision-locked (both): the hollow circle bullets in step text look like unticked checkboxes. 'Fingerprint 7f389eb02ba8' is jargon → use filled dots for list bullets, and move the fingerprint into the '…' menu or a details row.
- [severity: low] 12 lock-refused (both): the 'Rev A · Draft' dropdown plus a separate 'Draft' badge is redundant. 'Paste' in the phone bottom bar doesn't say what it pastes → drop the badge while in draft, and relabel 'Paste step' (or whatever it actually pastes).
- [severity: low] 11 lock-dialog (phone): the bottom sheet stops short of the screen bottom, so a sliver of the page (a blue button) shows beneath Cancel → anchor the sheet to the bottom edge, padding it for the safe area.
- [severity: low] 15 start-run-dialog (both): '✓ Stock for 2 runs.' is ambiguous → 'Enough stock for 2 runs' (or 'Parts in stock: enough for 2 runs').
- [severity: low] 19 home-populated (both): '1 part is low on stock' doesn't say which part → name it inline ('18650 cell is low: 3 left') when there are only one or two.



A note on the phone shots: 24, 25, 26, 27 and 30 are stitched full-page captures. The fixed bottom nav (and, in 30, the sticky Use/Move bar) shows up partway down the page and covers content there. I treat that as a capture artifact, not a bug. On a real phone those bars sit at the bottom of the screen.

### 21 parts-category
![](../../ui-audit-shots/21-parts-category-desktop.jpg) ![](../../ui-audit-shots/21-parts-category-phone.jpg)
**Who and why:** A new member told to "find the battery pack" or "check what we have in Electrical", or a veteran drilling down to a sub-category to add a part there.
**Instincts:**
- "I want to know where I am." First I'd read the big heading. It still says **Parts / 5 categories · year 26**, not "Electrical" (fails: the only sign that I'm inside Electrical is a small grey breadcrumb). Next I'd notice "All parts › Electrical" and the "IN ELECTRICAL" label (works once I spot them).
- "I want to open the battery pack." First I'd tap the "Battery pack" row. The category rows have a chevron and the part rows don't, so I'm not sure part rows are tappable, but I'd tap anyway (probably works). The "#" tile on every part tells me nothing and looks like a button.
- "I want to see how many 18650 cells we have." First I'd scan the rows (fails: no stock count on the list). Next I'd open the part.
**Verdict:** ⚠️ friction. The page header never changes to the category, and the part rows show no stock or chevron.

### 22 parts-filters
![](../../ui-audit-shots/22-parts-filters-desktop.jpg) ![](../../ui-audit-shots/22-parts-filters-phone.jpg)
**Who and why:** A veteran narrowing the list, for example to catalogue parts only or to find an obsoleted part.
**Instincts:**
- "I want only bought parts." First I'd open Filters → Kind → Catalogue (works).
- "I want to find that old part someone retired." First I'd tick "Show obsolete" or "Show void". I wouldn't know which (fails for a new member: "void" vs "obsolete" is jargon with no hint).
- "I want to go back to all categories." First I'd change the Category dropdown, or tap "All parts" in the breadcrumb. These are two controls doing the same job, and it's unclear if they stay in sync (friction).
- "I'm done filtering." I'd look for Apply or Clear. There's neither, so I'd tap outside and hope (works, presumably).
**Verdict:** ⚠️ friction. Unexplained "void", a Category filter that duplicates the breadcrumb, and no Clear.

### 23 new-part-dialog
![](../../ui-audit-shots/23-new-part-dialog-desktop.jpg) ![](../../ui-audit-shots/23-new-part-dialog-phone.jpg)
**Who and why:** A new member told to "add the new altimeter to the system", or a veteran adding a part they designed.
**Instincts:**
- "I want to add a part I bought." First I'd type the name straight into the focused Name field (works). The dialog defaults to **Designed**, so I'd likely create a bought part as designed (fails for a new member: nothing explains Designed vs Catalogue, even though Unit form right below gets a helpful hint). Next I'd hit Category "Choose…" and have to guess between Electrical > Avionics/Power, etc. (works but slow). I'd also look for MPN and supplier fields and not find them here.
- "I want to finish." I'd tap Create (works). On the phone the **Cancel button is cut off** by the bottom of the sheet.
- The "Mix (a phantom assembly…)" checkbox and "Tracking: Serial (suggested)" make a new member stop and worry about what they're breaking.
**Verdict:** ⚠️ friction. Kind defaults to Designed with no explanation, and the dialog uses jargon (phantom assembly, serial/lot tracking).

### 24 part-designed-locked
![](../../ui-audit-shots/24-part-designed-locked-desktop.jpg) ![](../../ui-audit-shots/24-part-designed-locked-phone.jpg)
**Who and why:** A member checking a designed assembly (Battery pack): what's in it, can we build one, how many exist. A lead deciding whether to change it.
**Instincts:**
- "I want to build one." First I'd look for a "Build" button at the top (fails: the only primary button is **Edit**). Next I'd open "Can we build it?" (collapsed, so the answer is hidden). Last I'd find "Made by → Build a battery pack Rev A" near the bottom.
- "I want to change the design." The page says **Locked** in green, yet the big blue **Edit** button and "Change BOM…" are right there. I'd tap Edit and not know whether I'm editing Rev A, which is supposedly locked, or starting Rev B (friction: the label doesn't say what happens).
- "I want to know what it costs." First I'd read the Total row: **$0.00 / 0 g**. That looks like a real answer until I read the small grey footnote saying both lines are left out (fails: a misleading number). The "?" chips in the Cost/Mass cells aren't explained in place.
- Visual: the "Made by" link sits in a full-width rounded box with the text pressed against the left edge and no padding. It looks broken.
**Verdict:** ⚠️ friction. Edit is primary on a locked part, "can we build it" is hidden, and the $0.00 total misleads.

### 25 part-catalogue
![](../../ui-audit-shots/25-part-catalogue-desktop.jpg) ![](../../ui-audit-shots/25-part-catalogue-phone.jpg)
**Who and why:** A member checking "do we have 18650 cells, where are they, where do I buy more".
**Instincts:**
- "I want to know how many and where." I'd read "10 available" and the row "L0001 10 Storage › Battery cabinet" (works). A new member won't know that L0001 is a lot number, and the bare "10" next to it has no label.
- "I want to take 4 cells." I'd look for a "Use" button on the part page (fails: none visible). Next I'd tap the L0001 row, assuming it opens the stock item (no chevron or other cue).
- "I want to order more." I'd look for the supplier. Suppliers is the **last** section on the page and says "None yet.", with no Add button in view mode (fails: I'd have to guess that the top Edit button is where suppliers go).
**Verdict:** ⚠️ friction. No Use action, an unlabeled lot row, and Suppliers buried at the bottom with no way to add from here.

### 26 part-catalogue-editing
![](../../ui-audit-shots/26-part-catalogue-editing-desktop.jpg) ![](../../ui-audit-shots/26-part-catalogue-editing-phone.jpg)
**Who and why:** A member filling in details for a bought part: price, mass, minimum stock, supplier, photo.
**Instincts:**
- "I want to set the price and save." I'd type in Estimated price, then look for a Save button at the bottom (fails: there's none). The only exit is a grey **"Done editing"** at the very top. I can't tell whether my typing saves itself or whether "Done editing" saves or discards. On the phone, after typing in Unit mass, I have to scroll about two screens back up to find it.
- "I want to add a supplier." First I'd look near Estimated price, whose hint mentions "the preferred supplier's price" (fails: suppliers are at the very bottom, under a separate "Edit suppliers" button, so edit mode has another edit mode inside it).
- "I want to change Unit form or Tracking." They're shown as plain text with no reason given for why they can't be edited.
- Minor: "Photos" appears only in edit mode, not when viewing (25). "Notes" heading is followed by a "Notes" label. "Markdown." under Description is jargon for a new member.
**Verdict:** ⚠️ friction. Save behaviour is unclear and the only exit sits at the top of a long form.

### 27 categories
![](../../ui-audit-shots/27-categories-desktop.jpg) ![](../../ui-audit-shots/27-categories-phone.jpg)
**Who and why:** A lead setting up or adding categories. A new member trying to decode "S26EPW_00003_A".
**Instincts:**
- "I want to understand a part number." I'd read the "How to read our part numbers" diagram (works well on desktop). On the phone **the diagram is clipped on the right**: the Revision/Part number descriptions and the Level 2 table are cut off.
- "I want to add a sub-category under Structures." I'd tap "Add sub-category", type a code and name, then tap "Save categories" (works). The edit page is filed under **More** while its breadcrumb says "Parts", so a lead who goes looking for it under the Parts tab won't find it there.
- "What's 'Code length per level: 1, 2'?" It's a free-text box that's actually fixed ("Fixed: parts are filed this year"), so it looks editable and isn't. The grey "S26EAV_00005_A · C26EAV_00005" next to each category is unlabeled. It's presumably the next number, but nothing says so.
- Minor: "How to read our part numbers" appears twice (section header and card title). On desktop the Power name field is narrower than Avionics because of the badge width, so the rows don't line up.
**Verdict:** ⚠️ friction. Good explainer, but it's clipped on the phone, and there's a locked field that looks editable plus unlabeled next-number previews.

### 28 stock-tab
![](../../ui-audit-shots/28-stock-tab-desktop.jpg) ![](../../ui-audit-shots/28-stock-tab-phone.jpg)
**Who and why:** A member on a phone in the lab asking "do we have M3×8 screws and where", or about to take some.
**Instincts:**
- "I want to find the screws." I'd type "M3" in search (works). The row says "C26SFA_00002 · 40 · Storage". The **"40" has no unit or label**, so I'd have to guess that it's a quantity.
- "I want to take some." I'd tap the row. Rows have no chevron, but I'd assume they open (probably works, see 30).
- "I want to scan a bin label to find what's in it." The only scan button here is "Scan to move", which sounds like it'll move something. There's a scan icon in the header, but nothing says what it does.
- Phone: "Export CSV" takes the top action row, above the tabs, even though nobody exports from a phone in the lab. The two filter dropdowns stack at different widths.
**Verdict:** ⚠️ friction. Unlabeled quantity, a scan button that sounds dangerous, and a low-value Export taking top space on the phone.

### 29 add-stock-which-part
![](../../ui-audit-shots/29-add-stock-which-part-desktop.jpg) ![](../../ui-audit-shots/29-add-stock-which-part-phone.jpg)
**Who and why:** A member who just unpacked an order and wants to put it into the system.
**Instincts:**
- "I want to add the 18650s that came in." I'd type "18650" (works, presumably results appear). But the dialog shows **no list before I type**. A new member who doesn't know what the part is called in the system ("battery cell"? "Molicel"? "P42A"?) gets a blank box with no recent or suggested parts.
- "This part isn't in the system yet." I'd look for "Create new part" (fails: not visible here). I'd have to cancel, go to Parts → New part, then come back.
- "I have a whole order." The hint "Use Import from CSV on the Parts tab" is plain text, not a link, and on the Parts tab Import is hidden behind "…".
- "Scan a part label": a fresh supplier bag has no team label yet, so this mostly helps veterans re-stocking labelled parts.
**Verdict:** ⚠️ friction. An empty picker before typing, no "create part" escape, and a CSV hint that isn't a link.

### 30 stock-item
![](../../ui-audit-shots/30-stock-item-desktop.jpg) ![](../../ui-audit-shots/30-stock-item-phone.jpg)
**Who and why:** A member holding a lot of 18650 cells who wants to take some, move the box, print a label, or record where they came from.
**Instincts:**
- "I want to take 4 cells." The blue primary button is **Move**, so my eye goes there first. Then I'd find the grey "Use" next to it (works, but the most common lab action isn't the primary one).
- "I counted the box and there are actually 9." I'd tap the "10" next to Quantity (fails: it's plain text, and there's no Adjust/Count button in view). It may be in "…" but that's not visible here.
- "I want to record the supplier and expiry." I'd type into Supplier and Expires. Expires is a free-text "YYYY-MM-DD" box rather than a date picker, and there's **no Save button**, so I don't know if it stuck. Supplier is free text here, while the part has a structured Suppliers list (25/26), so the two will drift apart.
- "L0001", "Traceability → What went into it" (for a bought cell) and "History verified: every recorded change is intact" all read as auditor language to a new member.
**Verdict:** ⚠️ friction. Move outranks Use, the count can't be corrected from here, and inline fields have no save feedback.

#### Findings

- [severity: high] 24 part-designed-locked (both): The BOM Total shows **$0.00 / 0 g** when every line is missing price and mass, so it reads as a real total → show "—" or "Incomplete: 2 of 2 parts have no price" in the Total cell itself, not in a footnote.
- [severity: high] 23 new-part-dialog (both): Kind defaults to **Designed** with no explanation, so new members will create bought parts as designed and get the wrong part number (S vs C) → add a one-line hint under each option ("Designed: we make it, has revisions" / "Catalogue: we buy it as-is"), and consider having no default so the user has to choose.
- [severity: high] 26 part-catalogue-editing (both): No visible Save. The only exit is a grey "Done editing" at the top of a long form, and it's unclear whether edits auto-save → show a "Saved" / "Saving…" status, and on the phone add a sticky bottom bar with a primary "Done" button.
- [severity: medium] 24 part-designed-locked (both): A locked revision has a big blue **Edit** primary button and "Change BOM…", and nothing says whether that edits Rev A or starts Rev B → on a locked rev, label it "New revision (Rev B)" and make "Build one" the primary action, with "Can we build it?" expanded by default.
- [severity: medium] 30 stock-item (both): **Move** is the primary button while **Use** (the everyday lab action) is grey. There's also no visible way to correct the quantity → make Use primary, and make Quantity tappable to open "Count / adjust".
- [severity: medium] 30 stock-item (both): Supplier, lot, expiry, price and notes are inline fields with no Save or saved indicator. Expiry is free text, and Supplier is free text that will drift from the part's Suppliers list → add save feedback, use a date picker, and make Supplier a picker from the part's suppliers.
- [severity: medium] 29 add-stock-which-part (both): The picker is empty until you type, has no "Create new part" escape, and the CSV hint is plain text → show recent and low-stock parts before typing, add a "Not listed? Create part" row, and make "Import from CSV" a link.
- [severity: medium] 25 part-catalogue (both): No Use/take action on the part page. The lot row "L0001 10" is unlabeled and has no chevron. Suppliers is last and has no Add in view mode → label the row ("Lot L0001 · 10 ea"), add a chevron, and move Suppliers up next to Manufacturer with an "Add supplier" button.
- [severity: medium] 27 categories (phone): The "How to read our part numbers" diagram is clipped on the right (Revision text, part-number text and the Level 2 table are cut off) → let the SVG scale to the container width, or stack the two tables and wrap the callouts.
- [severity: medium] 28 stock-tab (both): The quantity in each row ("· 40 ·") has no unit or label → render it as "40 ea", and put it at the right edge of the row as a number to scan by.
- [severity: medium] 21 parts-category (both): Inside a category the page title still says "Parts / 5 categories", so the only location cue is a small grey breadcrumb → make the title the category name ("Electrical") with the breadcrumb above it.
- [severity: low] 21 parts-category (both): Part rows have a meaningless "#" tile, no chevron and no stock count, while category rows do have chevrons → add a chevron and an "x in stock" figure, and use a kind icon or drop the tile.
- [severity: low] 22 parts-filters (both): "Show void" vs "Show obsolete" is unexplained jargon, the Category filter duplicates the breadcrumb, and there's no Clear or active-filter count → add a short hint to each checkbox, show a count badge on "Filters" plus a "Clear", and drop the Category select or keep it synced with the breadcrumb.
- [severity: low] 23 new-part-dialog (phone): The Cancel button's bottom edge is cut off by the sheet. "Liquid" wraps onto its own row in the Unit form segmented control → add bottom padding or safe-area inset to the sheet, and use a 2×2 grid for the unit forms.
- [severity: low] 23 new-part-dialog (both): "Mix (a phantom assembly…)" and "Tracking: Serial (suggested)" are jargon a first-day member will be afraid of → move both under an "Advanced" disclosure, and describe tracking as "Track each one individually (serial) / by batch (lot)".
- [severity: low] 24 part-designed-locked (desktop): The "Made by" link sits in a full-width bordered pill with no left padding, so the text touches the border → give it the same padding as the "Used in" row in 25.
- [severity: low] 27 categories (both): "Code length per level" looks like an editable text box but is fixed. The next-number previews ("S26EAV_00005_A · C26EAV_00005") are unlabeled. The page is under More while its breadcrumb says Parts. The heading "How to read our part numbers" appears twice → render the fixed value as text, label the previews "Next:", link to this page from Parts' "…" menu, and drop the duplicate heading.
- [severity: low] 28 stock-tab (phone): "Export CSV" takes the top action row on the phone, and "Scan to move" is the only labelled scan, which suggests scanning will move something → on the phone, move Export into "…" and offer a plain "Scan" that opens whatever was scanned.
- [severity: low] 26 part-catalogue-editing (both): Photos only appears in edit mode. Unit form and Tracking are read-only with no reason given. "Notes" is both heading and label. "Markdown." is jargon → show Photos in view mode too, add "(fixed once stock exists)" or similar, and drop the duplicate label and the Markdown hint.



### 31 stock-use-dialog
![](../../ui-audit-shots/31-stock-use-dialog-desktop.jpg) ![](../../ui-audit-shots/31-stock-use-dialog-phone.jpg)
**Who and why:** A member at the bench who just took cells out of the battery cabinet and wants the app to count them as gone. Main jobs: (1) record that I used 4 of the 10 cells; (2) record that I used the whole lot.
**Instincts:**
- I want to record 4 used. First I'd type "4" in the focused box (works). Then I'd see "Unit" with a grey "ea" in what looks like an empty text box and wonder whether I have to type "ea" myself or whether I can change units (fails: the box reads as a required empty field, not a fixed label). Next I'd look at "Reason" and not know whether I can skip it, because nothing says optional. Last I'd tap Use.
- I want to record that I used all of it. First I'd tap "All of it" (works, and it's a good shortcut).
- The help text says to "use Install" for parts going into an assembly. My first instinct is to look for an Install button. The page behind the dialog only shows Label / Use / Move / ···, so Install isn't visible here (it may be in the ··· menu).
**Verdict:** ⚠️ friction. The core flow works, but the Unit box looks like something I have to fill in, and the Reason field doesn't say whether it's optional.

### 32 locations
![](../../ui-audit-shots/32-locations-desktop.jpg) ![](../../ui-audit-shots/32-locations-phone.jpg)
**Who and why:** (1) A new member asking "where is the thing I need?"; (2) a veteran or lead setting up shelves/bins; (3) a lead doing a stock count of one location.
**Instincts:**
- I want to see what's in the Battery cabinet. First I'd tap "Battery cabinet · 1" in the tree (probably works). Before that I'd be confused that Storage shows only the M3×8 screws, because the 18650 cells live in a location inside it, and "Include locations inside" is a pill with no clear on/off state.
- I want to add a new top-level area, like "Launch box". First I'd hit the big blue "Add location inside", but that nests the new location under Storage (fails for this job). Next I'd look for an "Add location" button at the top of the page or under the tree. None is visible.
- I want to count this bin. "Count this location" works and is clear.
**Verdict:** ⚠️ friction. The primary button only nests locations, there's no visible way to add a top-level one, and the "Include locations inside" toggle has no visible state. On the phone the four action buttons wrap into a ragged three-row stack (Label alone on the right, Rename alone on its own row).

### 33 low-stock
![](../../ui-audit-shots/33-low-stock-desktop.jpg) ![](../../ui-audit-shots/33-low-stock-phone.jpg)
**Who and why:** A lead or purchasing person deciding what to reorder before the next build.
**Instincts:**
- I want to know what to buy and how much. First I'd read the row: "40 available · minimum 50 · At or below the minimum". I'd have to work out "buy at least 10" myself, and there's no supplier or price (partial). Next I'd tap the row to get to the part and its supplier (probably works). Last I'd want "copy as shopping list" or "mark ordered", and neither is visible.
- The footer mentions "Projections", but no projection is shown anywhere on the screen. A new member wouldn't know what that word refers to.
**Verdict:** ⚠️ friction. The page tells me what is low but not how many to buy. "At or below the minimum" just repeats the section heading, and "Projections" points at something that isn't on screen.

### 34 search
![](../../ui-audit-shots/34-search-desktop.jpg) ![](../../ui-audit-shots/34-search-phone.jpg)
**Who and why:** Anyone looking for a thing by name. (1) A new member trying to find "the battery procedure"; (2) a veteran jumping to a part or a run in progress.
**Instincts:**
- I want to open the battery procedure. First I'd type "battery" and tap the Procedures card (works).
- I want the battery pack part. First I'd tap the Parts result. It's a bare blue line of monospace text jammed against the left edge of an empty pill with no padding, icon or chevron, so it doesn't look like the other results (works, but looks broken).
- I want to find where the batteries are physically. The "Battery cabinet" location and the 18650 cell stock items aren't in the results, and there's no Locations or Stock section (fails for a "where is it" search, as far as this screen shows).
- "Show inactive" is a full-width pill that looks like a second text input, not a toggle.
**Verdict:** ⚠️ friction. Procedures and runs work, but the Parts result renders broken, stock and locations don't come up, and the "Show inactive" toggle looks like a text field.

### 35 members
![](../../ui-audit-shots/35-members-desktop.jpg) ![](../../ui-audit-shots/35-members-phone.jpg)
**Who and why:** An admin (a team lead) who just made the workspace. Jobs: (1) get the whole team in; (2) make a co-lead an admin; (3) check who's in.
**Instincts:**
- I want to get my team in. First I'd paste a column of emails from the club roster into the box and hit Add (works, and pasting several at once is supported). Second, I'd want one link to drop in the team Discord. Invite links are on the same page (good), but on the phone the link form is below the fold and the text above it is partly hidden behind the bottom nav. The two flows also have different default roles: Editor for email adds, Viewer for links. Nothing explains why.
- I want to make my co-lead an admin. The help text says "add them first, then change their role", so it's two steps (friction). On my own row "Admin" is plain grey text with no dropdown look, so I can't tell whether roles are changed by tapping that text.
- The member row has no inner padding: "Avery Lee(you)" and the email sit flush against the card's left border, "Admin" touches the right border, and there's no space before "(you)".
**Verdict:** ⚠️ friction. Bulk add works, but the member row looks broken, the role doesn't look editable, the admin path takes two steps, and the default roles differ between email and link invites.

### 36 workspace-settings
![](../../ui-audit-shots/36-workspace-settings-desktop.jpg) ![](../../ui-audit-shots/36-workspace-settings-phone.jpg)
**Who and why:** An admin who wants to (1) rename the workspace, (2) archive it at the end of the season, or (3) leave it.
**Instincts:**
- I want to rename it. I'd edit the name and tap Save, which is greyed out until something changes (works).
- I want to archive it. "Archive workspace" with "nothing is deleted, can be undone" is clear (works).
- I want to leave. It tells me why I can't and links to Members (works).
**Verdict:** ⚠️ friction (visual only). The jobs work, but the layout is unlike every other page. It's a narrow centred column with a large empty band above the title (about 120 px on desktop, about 250 px on the phone), so the page looks half-loaded. Other pages are left-aligned at the content edge with the title right under the nav.

### 37 account-settings
![](../../ui-audit-shots/37-account-settings-desktop.jpg) ![](../../ui-audit-shots/37-account-settings-phone.jpg)
**Who and why:** (1) A new member fixing how their name shows on runs; (2) a veteran switching to dark mode for the dim lab, or managing offline storage.
**Instincts:**
- I want to change my display name. I'd edit it and tap Save (works). Save is blue and enabled even before I change anything, while Save in Workspace settings is disabled until there's a change, so the two pages disagree.
- I want dark mode. I'd tap "Dark" (works, and it's clear).
- I want to keep a procedure offline. The text tells me to use the ··· menu on the procedure. That's an indirect route, but it's explained (works). The rest of the offline section is below the fold, so not visible here.
- The page title is just "Settings", while the other one is "Workspace settings". A new member who came in through "Settings" in the account menu (39) can't tell which settings these are.
**Verdict:** ⚠️ friction (low). Everything works. The title is ambiguous and the Save button behaves differently from the one in Workspace settings.

### 38 switcher-open
![](../../ui-audit-shots/38-switcher-open-desktop.jpg) ![](../../ui-audit-shots/38-switcher-open-phone.jpg)
**Who and why:** (1) A veteran switching between the team workspace and a personal or other workspace; (2) someone who wants to create or join another workspace.
**Instincts:**
- I want to switch workspace. I'd tap "Rocket team ▾" and pick another one (works, though only one exists here).
- I want to create a new workspace. I'd open this menu and look for "+ New workspace". Only "All workspaces" is there, so I need an extra hop (friction).
**Verdict:** ⚠️ friction (low). Switching works, but creating a new workspace needs an extra step, because "New workspace" isn't in the switcher menu.

### 39 account-menu
![](../../ui-audit-shots/39-account-menu-desktop.jpg) ![](../../ui-audit-shots/39-account-menu-phone.jpg)
**Who and why:** (1) Any member who wants to sign out, for example on a shared lab tablet; (2) someone installing the PWA; (3) someone checking which account they're signed in as.
**Instincts:**
- I want to sign out. I'd tap the person icon, then "Sign out" (works).
- I want to install the app on my phone. "Install the app" is right there (works).
- I want to check which Google account I'm using. On the phone the header is only an icon, and the menu doesn't show my name or email either (fails on the phone).
- "Settings" here opens account settings, but nothing says so. A lead looking for workspace settings would likely tap this first.
**Verdict:** ⚠️ friction. On the phone the menu doesn't show who is signed in, and "Settings" doesn't say whose settings it opens.

### 40 all-workspaces
![](../../ui-audit-shots/40-all-workspaces-desktop.jpg) ![](../../ui-audit-shots/40-all-workspaces-phone.jpg)
**Who and why:** (1) A lead creating a team workspace; (2) a member opening their personal space; (3) a new member who was told "you've been added" and is looking for the team.
**Instincts:**
- I want to make a workspace. There are two ways: the blue "New workspace" button and a "Create a personal workspace" link. I'd hesitate over which one I want and how they differ (friction).
- I want to get back into Rocket team. I'd tap its row (works). On the phone the bottom nav is gone on this page, so tapping the row is the only obvious way back.
- I'm a new member who expected to see my team here and it isn't listed. There's no "Have an invite link? Paste it here" or "Ask your lead to add your email" hint (not visible here).
- On the phone, the "Want somewhere private… Create a personal workspace" text has a huge gap between its two lines (about 80 px of line height), as if the link is a block element.
**Verdict:** ⚠️ friction. The two creation paths overlap without explanation, a member who expected to be added gets no help, and the personal-workspace line is mis-spaced on the phone.

#### Findings
- [severity: high] 34 search (both): Locations and stock items don't come up in search ("battery" doesn't find "Battery cabinet" or the 18650 cells in it), so "where is X physically?" fails from search → include locations and stock items as result sections. Match stock items on their location name too.
- [severity: medium] 32 locations (both): The only "add" button is "Add location inside", and no visible control adds a top-level location → add an "Add location" button above or below the tree for the root, and keep "Add location inside" as a secondary action on the selected location.
- [severity: medium] 34 search (both): The Parts result is a bare monospace link flush against the left edge of an empty pill, with no padding, icon or chevron → render it with the same card component as Procedures and Runs (icon, part name as the title, part number as the subtitle, chevron).
- [severity: medium] 35 members (both): The member row has no inner padding (name, email and "Admin" touch the card borders), "Lee(you)" has no space, and the "Admin" role is plain text that doesn't look editable → give the row the standard card padding, render the role as a dropdown or chip with a chevron, and add the space.
- [severity: medium] 31 stock-use-dialog (both): "Unit" looks like an empty input with grey placeholder "ea", so users think they must type it, and "Reason" doesn't say whether it's required → show the unit as a fixed suffix inside the quantity field (e.g. "[   4   ] ea"), or as a real select with "ea" filled in. Label the other field "Reason (optional)" if it is optional.
- [severity: medium] 33 low-stock (both): The rows show the minimum but not how many to buy, and give no supplier or reorder action → show "need 10 more" (or "order to reach N") plus the supplier on each row. Drop the duplicate "At or below the minimum" text. Remove the "Projections" sentence or show the projection.
- [severity: medium] 39 account-menu (phone): The menu doesn't show who is signed in. The header is only an icon on the phone, so there's no way to see the account → add a non-clickable header in the menu with the display name and email.
- [severity: medium] 35 members (both): Email adds default to Editor while invite links default to Viewer, and making someone admin takes two steps → use one default role everywhere (or say why they differ), and offer "Admin" in the role dropdown on the member row so promoting is one tap after adding.
- [severity: low] 37 account-settings / 39 account-menu (both): "Settings" is ambiguous next to "Workspace settings" → rename the menu item and the page title to "Account settings".
- [severity: low] 37 account-settings (both): Save is enabled before any change, while Save in Workspace settings stays disabled until there's a change → make both disabled until the form is dirty.
- [severity: low] 36 workspace-settings (both): It uses a narrow centred column with a large empty band above the title, unlike every other page → use the standard left-aligned page width with the title directly under the nav.
- [severity: low] 34 search (both): "Show inactive" is a full-width rounded box that reads as a second text input → make it a compact checkbox or switch chip next to the Search button.
- [severity: low] 32 locations (both): The "Include locations inside" pill has no visible on/off state. On the phone, Label / Count / Add / Rename wrap into a ragged three-row stack → give the pill a checked state (a checkmark or a filled style), and on the phone put the primary action full-width with the others in a "···" menu or one even row.
- [severity: low] 38 switcher-open (both): The switcher has no "New workspace" entry, so creating one means going through All workspaces → add "+ New workspace" at the bottom of the switcher menu.
- [severity: low] 40 all-workspaces (both): "New workspace" and "Create a personal workspace" overlap without explanation, and there's no help for a member who expected to see their team → show both as options with a one-line difference each (e.g. "Team: invite others" / "Personal: just you"), and add "Expecting your team? Open the invite link your lead sent, or ask them to add <email>."
- [severity: low] 40 all-workspaces (phone): The "Want somewhere private… Create a personal workspace" line has about 80 px between its two lines → fix the link's line-height/display so it wraps like normal inline text.
- [severity: low] 34 search / 38 switcher-open (both): Run subtitles read "Build a battery pack ·Started …", missing a space after the dot → add the space.


## Round 2: with real data (2026-12-11)

Cooper loaded his team's InvenTree backup (46 categories, 58 parts, two-revision parts, a mix) and
found problems the seeded audit missed. The audit used a two-category tree, one revision per part,
a handful of parts, and dialogs photographed before anything was typed in them, so long lists,
revision history and open dropdowns never appeared.

| Problem | Fix |
|---|---|
| Add stock's part search was cut off at the dialog's edge | A picker inside a dialog lays its matches out in the dialog, which grows and scrolls |
| Every revision shown side by side (Rev A, Rev B buttons; "also S…_A"; "Rev A, B" in Used in; the procedure's full revision list) | The newest revision shows; older ones are in a "Rev B · latest" menu on parts and under "Older revisions (N)" on procedures; lists name only the newest revision |
| BOM CSV downloads (and the KiCad import) as page buttons | In the BOM's ⋯ menu |
| The old InvenTree number as a parameter, next to an Edit button | Old numbers are their own read-only field ("was 27_152002_B" in the header), set by the import's new "Old part number" column; search, label scans and re-imports match them |
| "Also uses" was its own section above the table of what a run uses | Rows of the "Each run uses" table marked "not on the BOM", added with its + row |
| Category editor: 46 rows of inputs; a parent's code looked editable though parts below depend on it | One line per category, closed under chevrons, actions in ⋯, a dialog per change that saves at once; codes part numbers use show 🔒 and only the name can change |

**Lesson for the audit:** seed it with a real-sized tree and parts with several revisions, and
photograph each picker with text typed in it.
