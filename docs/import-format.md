# Procedures import format (v1)

This document specifies the Markdown files that Procedures accepts on **Import procedure**. It is written so that a person or an AI agent can convert free-form procedures (notes, Word documents, checklists) into files that import without errors.

Requirement words: **MUST** = the import fails if this is not met. **SHOULD** = recommended for a good result; the import still works without it.

The authoritative implementation is `crates/core/src/markdown.rs` (function `parse`). If this document and that code disagree, the code wins. Please report the difference.

---

## 1. What an import does

- One file becomes **one new procedure**. Its first revision, **Rev A**, is created as an editable **draft**. Nothing is locked, so it can be reviewed and fixed in the app before use.
- The import is all-or-nothing. If the file breaks any MUST rule, nothing is created, and the app lists every problem with its line number.
- Run exports (`kind: run`) are always refused. Only procedure definitions can be imported.

## 2. The file

| Rule | Requirement |
|---|---|
| F1 | MUST be UTF-8 text. A leading byte-order mark is allowed. |
| F2 | MUST be at most 5 MB. |
| F3 | Line endings MAY be LF or CRLF. |
| F4 | SHOULD use the extension `.md`. |
| F5 | A `.zip` MAY be imported instead. It MUST contain the `.md` file at its top level (not in a folder), plus optional images in an `images/` folder (see §8). |

The file has four parts, in this order:

1. Front matter (§3)
2. Title line (§4)
3. Steps and substeps (§5), each with optional instructions (§6) and an optional verify block (§7)

## 3. Front matter

The file MUST start with a front matter block: a line containing exactly `---`, then `key: value` lines, then another line containing exactly `---`.

```
---
format: procedures/v1
kind: revision
procedure: "Make a rocket"
description: "Build and prepare a model rocket for launch."
---
```

| Key | Required | Value |
|---|---|---|
| `format` | MUST | Exactly `procedures/v1`. |
| `kind` | MUST | Exactly `revision`. (`run` is refused.) |
| `procedure` | MUST | The procedure's title: 1–200 characters, one line, not blank. |
| `description` | optional | Up to 2,000 characters. Use `\n` inside a double-quoted value for line breaks. |
| anything else | ignored | For example `revision`, `locked` and `hash` from an export. These are allowed and ignored. |

Rules:

- **FM1.** Keys MUST use only lowercase letters, digits and `_`, and MUST be followed by `:`.
- **FM2.** Values MAY be written three ways:
  - **Double-quoted** (recommended), with JSON escapes: `"Say \"hi\""`, `"Line 1\nLine 2"`.
  - **Single-quoted**, with `''` for an apostrophe: `'It''s ready'`.
  - **Plain**, e.g. `kind: revision`. Text after ` #` (a space then `#`) is treated as a comment and dropped.
- **FM3.** Quote every title and description that contains `:`, `#`, quotes, or leading or trailing spaces. Simplest rule: always double-quote `procedure` and `description`.
- **FM4.** Blank lines and lines starting with `#` inside the front matter are ignored. If a key appears twice, the last value wins.

## 4. Title line

After the front matter, and after any blank lines, the next line MUST start with `# ` (hash, space). Its text is not used; the title comes from `procedure:`. Write it as `# <title> — Rev A` by convention.

## 5. Steps and substeps

A procedure is a list of **steps**. Each step MAY contain **substeps**. There are only two levels.

| Rule | Requirement |
|---|---|
| S1 | A step heading MUST be `## N.` then a space and the title, e.g. `## 3. Glue the fins`. Steps MUST be numbered 1, 2, 3… in order, with no gaps or repeats. |
| S2 | A substep heading MUST be `### N.M` then a space and the title, e.g. `### 3.2 Let it dry`. `N` MUST be the number of the step it belongs to, and the substep MUST come after that step's own content. Substeps MUST be numbered 1, 2, 3… within their step. Note there is **no dot after M**. |
| S3 | There MUST be a space between the number and the title. `## 1.Cut` is not a heading. |
| S4 | Titles MUST be one line and at most 200 characters. A title MAY be empty (`## 4.`), but SHOULD NOT be. |
| S5 | Between the title line and the first step, and between steps, only blank lines are allowed. Any other text outside a step is an error. |
| S6 | There MUST NOT be more than 2,000 steps and substeps in total. |
| S7 | Levels deeper than substeps (`####`) are not steps. Treat them as instruction text (§6), or flatten them into substeps. |

## 6. Instructions

Everything between a heading and its verify block, or the next heading if there is no verify block, is that step's **instructions**.

- **I1.** Instructions are Markdown: paragraphs, **bold**, *italic*, lists, numbered lists, tables, `code`, code blocks, links (http, https, mailto) and task lists (`- [ ] item`).
- **I2.** Raw HTML is not rendered; it shows as text. Do not use HTML.
- **I3.** External images (`![x](https://…)`) are not shown. Describe the picture in words, or include it in a zip (§8).
- **I4.** Escape structure-like lines. A line that begins with `#`, or with ```` ```verify ````, MUST be written with one extra leading backslash: `\## Notes`, `\```verify`. On import, exactly one leading backslash is removed from such lines.
  - Without the backslash, a line like `## 2. something` inside instructions would start a new step.
  - Simplest rule: put a backslash before every instruction line that starts with `#`. Better still, don't use Markdown headings inside instructions; use **bold** text instead.
- **I5.** Blank lines at the start and end of the instructions are dropped; inner blank lines are kept.
- **I6.** At most 50,000 characters per step. No control characters (tabs are fine).
- **I7.** A step MAY have no instructions at all.

## 7. Verify blocks (what the person running the procedure records)

A step MAY end with one verify block, listing the things to check or record before the step can be completed. A step without one is completed with a single tap.

````
```verify
- type: number
  label: "Resistance"
  unit: "Ω"
  min: 1.0
  max: 2.5
  optional: false
- type: checkbox
  label: "Leads disconnected"
```
````

Block rules:

| Rule | Requirement |
|---|---|
| V1 | The block MUST open with a line starting with ```` ```verify ```` and close with a line that is exactly ```` ``` ````. |
| V2 | It MUST come after the step's instructions. After the closing ```` ``` ````, only blank lines may follow until the next heading. |
| V3 | At most one verify block per step, and at most 100 verifications per step. |
| V4 | Each verification starts with a line `- key: value`, usually `- type: …`. Its other fields follow on lines indented with two spaces: `  key: value`. Blank lines are ignored. Any other line inside the block is an error. |
| V5 | Values follow the same quoting rules as the front matter (FM2). Double-quote labels and units. |

Fields:

| Field | Applies to | Required | Value |
|---|---|---|---|
| `type` | all | MUST | One of `checkbox`, `text`, `number`, `image`. (`image` is the photo verification.) |
| `label` | all | SHOULD | What to record, e.g. `"Resistance"`. One line, at most 200 characters. |
| `optional` | all | no | `true` or `false`. Default `false`, meaning required: it must be filled in before the step can be completed. |
| `min` | number | no | Lowest acceptable value. |
| `target` | number | no | Ideal value, shown as guidance. |
| `max` | number | no | Highest acceptable value. MUST NOT be below `min`. |
| `unit` | number | no | E.g. `"mm"`, `"V"`, `"°C"`. One line, at most 32 characters. |
| `decimals` | number | no | Whole number 0–12. Kept for compatibility; not needed. |

- **V6.** Numbers MUST be plain decimals: optional `+` or `-`, digits, optional `.` and digits, e.g. `5`, `-0.25`, `1.50`. No units, thousands separators, spaces or exponents (`1e3` is invalid). At most 40 characters.
- **V7.** `min`, `target`, `max`, `unit` and `decimals` MUST only appear on `number` verifications.
- **V8.** Unknown field names are errors. Check the spelling (`optional`, not `required`).
- **V9.** Values outside `min`/`max` never block a run; they are flagged as issues. Use `min`/`max` for real limits only.

What each type does when the procedure is run:

| Type | The person running it… |
|---|---|
| `checkbox` | ticks a box (e.g. "Seal intact"). |
| `number` | types a number, checked live against `min`/`max`. |
| `text` | types free text (e.g. a lot number or name), up to 10,000 characters. |
| `image` | takes or attaches one or more photos. |

## 8. Images (zip only)

Instructions MAY show images that come with the file:

- **IM1.** Put the image files in the zip's `images/` folder, named `<sha256>.<ext>`. Here `<sha256>` is the 64-character lowercase hex SHA-256 of the file's exact bytes, and `<ext>` is `jpg`, `jpeg`, `png` or `webp`.
- **IM2.** Reference them in instructions as `![Alt text](images/<sha256>.jpg)`.
- **IM3.** At most 100 images per step.
- **IM4.** An image whose name doesn't match its contents is skipped (the import still succeeds and reports it as missing). When converting from documents without the image files, leave images out and describe them in words instead.

## 9. Converting unformatted procedures (guidance for agents)

1. **Keep the author's meaning.** Rewrite for clarity and structure, but don't add, drop or change technical content: values, torques, limits, warnings, order.
2. **One action per step.** Start each step title with a verb: "Cut the body tube to length", not "Body tube". Put details, cautions and sub-points in the instructions.
3. **Use substeps** for actions that belong together under one step ("Assemble the motor mount" → 2.1, 2.2…). Use only one level of nesting (S7).
4. **Turn checks into verifications.**
   - A measurement becomes `number`, with `unit`, plus `min`/`max` only when the source states a tolerance.
   - A confirmation ("make sure…", "verify that…", "check…") becomes `checkbox`.
   - A record ("note the serial number", "initial here") becomes `text`.
   - Evidence ("photograph…") becomes `image`.
5. **Never invent limits.** If the source says "about 300 mm" without a tolerance, use a `number` with `unit: "mm"` and `target: 300`, and no `min`/`max`.
6. **Optional means optional.** Set `optional: true` only when the source makes the check optional ("if available", "optionally").
7. **Warnings stay with their step.** Put them first in the instructions, in bold: `**Caution:** wear eye protection.`
8. **Avoid headings inside instructions** (I4). Use bold lead-ins instead.
9. **One procedure per file.** If the source contains several procedures, produce several files.
10. **Self-check before returning a file:**
    - Front matter has `format`, `kind: revision` and a quoted `procedure`.
    - A `# ` title line follows it.
    - Steps are numbered 1…n, and substeps N.1…N.m, with no dot after M.
    - Every heading has a space before its title.
    - Every verify block closes with ```` ``` ````, comes last in its step, and uses only known fields.
    - All numbers are plain decimals.

## 10. Common errors

| Message (abridged) | Cause |
|---|---|
| expected front matter starting with --- | The first line isn't `---`. |
| unsupported format | `format:` isn't exactly `procedures/v1`. |
| this is a run export | `kind: run`. Export the procedure instead. |
| expected the `# Title — Rev X` line | Missing `# ` line after the front matter. |
| expected a step heading | Text outside any step, or a malformed heading such as `## 1.Title` or `##1. Title`. |
| expected step N, found step M | A step number is skipped or repeated. |
| substep a.b is not under step a | A substep's first number doesn't match the step it follows. |
| unexpected text after the verify block | Text after a step's verify block, or a second verify block. |
| verify block is not closed | Missing the closing ```` ``` ````. |
| unknown verification field / type | A misspelled key, or a type other than checkbox, text, number, image. |
| … is not a number | A unit or comma inside a number, e.g. `min: 1,5` or `max: 10mm`. |
| min is greater than max | Limits are reversed. |
| … must be a single line / is longer than … | A title or label has a line break or is too long. |

---

## Example

**Input** (unformatted, as someone might write it):

> Rocket prep. First cut the body tube to 300mm, it has to be within 2mm either way. Glue the 3 fins on — make sure they're square, and note which glue batch you used. Let it dry. Then pack the chute (CAUTION: don't pack it wet!) and take a picture of the finished rocket if you can.

**Output** (ready to import):

<!-- example:start -->
````markdown
---
format: procedures/v1
kind: revision
procedure: "Rocket prep"
description: "Cut, assemble and pack a model rocket before launch."
---

# Rocket prep — Rev A

## 1. Cut the body tube to length

Measure from the top edge and cut with the tube cutter.

```verify
- type: number
  label: "Tube length"
  unit: "mm"
  min: 298
  target: 300
  max: 302
```

## 2. Glue the fins

Glue all three fins to the body tube.

```verify
- type: checkbox
  label: "Fins square to the body"
- type: text
  label: "Glue batch"
```

### 2.1 Let the glue dry

Leave the rocket upright until the glue has fully cured.

## 3. Pack the parachute

**Caution:** never pack the parachute wet.

```verify
- type: checkbox
  label: "Parachute dry before packing"
```

## 4. Photograph the finished rocket

```verify
- type: image
  label: "Finished rocket"
  optional: true
```
````
<!-- example:end -->
