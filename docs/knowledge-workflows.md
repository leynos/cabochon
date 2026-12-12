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
The comparator below describes published workflows. Actual switches and
completion times in an established vault remain unmeasured.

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
