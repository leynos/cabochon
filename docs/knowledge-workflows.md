# Evaluate continuity across focused editors

Use `cargo test -p cabochon-workspace evaluation::workflows` to create an
isolated project, perform four tasks and exercise a failure sequence. This is a
repeatable integration exercise. It cannot establish user preference, elapsed
editing time or parity with an individual's configured vault.

## Comparison protocol

Use equivalent content in a disposable Obsidian vault with internal link
updates enabled, Bases, Mermaid and a separate image editor. Record whether the
reference is still editable at the point of reuse. Count a switch only when the
person changes applications. Record failed steps as well as completed tasks.

| Task                      | Obsidian comparison                                                                                        | Cabochon completion condition                                                 |
| ------------------------- | ---------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------- |
| Reorganize a reading note | Rename the destination with [internal link updates](https://help.obsidian.md/links) enabled.               | The old link retains its destination key and the tree shows the new location. |
| Correct a cost            | Edit a numeric note property in a [Bases table](https://help.obsidian.md/plugins/bases).                   | Return from the frame editor and read 8 in the embedded cell.                 |
| Repair a diagram          | Correct a [Mermaid block](https://help.obsidian.md/advanced-syntax) in a note.                             | The note shows the repaired edge and numeric vertex label.                    |
| Annotate a figure         | Change a pixel in the source of an [embedded image](https://help.obsidian.md/embeds) with an image editor. | Return from the paint editor and observe the edited red channel.              |

## Measurement

The `evaluate` mode runs 1 to 64 ordered requests in one project session. Each
step has a `request` and an optional `check` containing a JSON `pointer` and an
expected `equals` value. Each check counts as a task. A missing field, refusal
or mismatched value cannot count as completion. The suite separately checks the
final tree and all retained placements.

Application switches count transitions between the note context and focused
editor contexts, including refused attempts. Each stale projection counts once
per observation. Missing focused providers and unavailable or malformed
placements count as provider failures. An unavailable placement may also
indicate a missing source. Refusals count failed commands. A refusal leaves
earlier successful commands committed and the next step runs. Use disposable
data. The local metrics recorder exports six numeric totals to standard output
and retains no event log.

## Observed outcome

All four checked outcomes matched in the automated exercise. Eight context
changes included a failed editor activation and a return to notes. The recovery
sequence observed one stale pin, two provider failures and one refusal. A
subsequent read recovered the modified pixel and the original placement
identities. The test compares the entire count report against a fixed snapshot.
See [ADR 0018](adrs/adr-0018-narrow-live-tools.md).

## Desktop comparison

On 12 December 2026 the comparison used the Linux amd64 package from
[Obsidian 1.15.1](https://github.com/obsidianmd/obsidian-releases/releases/tag/v1.15.1)
in a private Xvfb display. The downloaded Debian archive matched the published
SHA-256 digest
`f77b6dfc8c040214f2febad2b1b9b051b6a838a47b0f4fb90a31cfcb79b8fcec`. Only
disposable content and core features were used. Keyboard and pointer input
drove the application. Inspect the saved files independently of the display.

### Reproduction

1. Enable automatic internal link updates. Create a note called Reading with
   a numeric property `amount` set to 5. In Research, add `[[Reading]]`,
   `![[Costs.base]]`, a Mermaid code block containing `broken`, and
   `![[Figure.png]]` on separate lines. Use a black 72 by 72 pixel image. Use
   the following contents for `Costs.base`.

   ```yaml
   filters: file.name == "Reading" || file.name == "Relocated"
   views:
     - type: table
       name: Costs
       order:
         - file.name
         - note.amount
   ```

2. Rename Reading to Relocated via the inline title. Use the move command
   to put it into Archive. Open Research and follow the updated link.
3. Edit the embedded numeric cell to 8 and inspect the moved note's
   property. Replace the invalid diagram source with two lines, `flowchart LR`
   and `A[5] --> B`. Leave the block to view the edge.
4. Move the image outside the vault. Inspect the open note after two
   seconds, then reopen it. Restore the file with the original name after
   colouring the corner and centre pixels red. The second pixel allows a
   display check away from rounded corners. For example, run this command in
   the vault using ImageMagick 7 with the original file in its parent.

   ```sh
   magick ../original.png -fill red -draw "point 0,0 point 36,36" Figure.png
   ```

### Observations

Obsidian updated one link. Research retained the link after the move. The table
and the moved note both showed 8. A visible syntax diagnostic gave way to the
repaired edge from 5 to B. The missing file left the black image visible at the
first observation. Reopening showed a missing-file diagnostic. Restoring the
image refreshed the embed. A screen capture at the centre changed from black to
RGB (255, 0, 0).

All four tasks succeeded in both exercises. For Obsidian the first three tasks
stayed inside the application. The image edit required one round trip to an
external tool. The Cabochon exercise recorded six transitions for the three
successful focused edits and two more for the refused activation and return.
These are logical editor changes. Neither count measures human effort. A
missing file and a disabled provider are distinct faults. Only Cabochon
exercised a deliberately pinned revision in this comparison.

The [two-source test](../crates/cabochon-workspace/tests/notes/formula.rs) also
checked the concrete value of preserving a relationship through a move and a
subsequent edit. [ADR 0019](adrs/adr-0019-keep-formula-scope.md) records the
resulting scope decision.
