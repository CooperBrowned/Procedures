# UI flows

One document per thing a person does in Procedures, each mapping how they get there from the home
screen: how it works today, what's wrong with it, and how it should work. The point is a navigation
designed from the tasks people actually do, rather than whatever grew around each feature.

Read [navigation.md](navigation.md) first: it is the proposed navigation model every flow's
"Proposed" section uses.

## The test for every decision

> Does this make the app easy for a **new user**, without being **annoying to a veteran**?

Both, every time. A new user must find the thing with no instructions. A veteran must never wait on
a screen, a confirmation or a hint they no longer need. In practice:

- **Visible first, fast later.** The main way to do something is visible and labelled. Veterans get
  shortcuts on top (search, scan, remembered choices, keyboard), never instead.
- **Remember, don't re-ask.** The last workspace, location, filter or label size used is the next
  default.
- **Explain once, then get out of the way.** First-use explanations sit in empty states, where they
  vanish by themselves once there is content, never in pop-ups that have to be dismissed.
- **Confirm only what can't be undone.** Locking a revision, voiding a part or completing a run asks;
  routine edits don't.
- **No dead ends.** Every empty or no-permission state says what to do next and offers the button.

## Who uses it

| Person | Where | Mostly |
|---|---|---|
| **Team member** (most people) | Phone in the shop, sometimes desktop | Runs assigned to them, finding parts and stock, adding and using stock, scanning labels |
| **Lead / author** | Desktop | Writing procedures, parts and BOMs, assigning runs, inviting people |
| **Workspace admin** | Desktop | Members, invite links, categories and part numbering |
| **Solo user** | Either | Everything above, in a personal workspace |

Most people arrive through a team's **invite link** and should land in that team's workspace. A
personal workspace is something you ask for, not something you get by accident (WS-03, v0.4).

## Flow documents

Each one follows [_template.md](_template.md). Taps are counted from the home screen of the
workspace someone usually works in.

| Area | Flows |
|---|---|
| Getting in | [first sign-in from an invite](getting-in/first-sign-in-from-invite.md) · [sign in again](getting-in/sign-in-again.md) · [join another workspace](getting-in/join-another-workspace.md) · [switch workspace](getting-in/switch-workspace.md) · [create a team workspace](getting-in/create-team-workspace.md) · [create a personal workspace](getting-in/create-personal-workspace.md) · [first sign-in with no invite](getting-in/first-sign-in-no-invite.md) |
| Procedures | see [procedures/](procedures/) |
| Runs | see [runs/](runs/) |
| Parts and BOMs | see [parts/](parts/) |
| Stock, locations and labels | see [stock/](stock/) |
| Building parts | see [build/](build/) |
| Workspace and account | see [workspace/](workspace/) |

[summary.md](summary.md) lists every flow with its tap count today and as proposed, and the changes
the proposals need, in build order.
