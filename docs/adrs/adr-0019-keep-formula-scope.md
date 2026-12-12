# ADR 0019. Keep the formula exercise limited to the active selection

## Status

Accepted on 2026-12-12. Retain the explicit formula and defer wider automation.

## Date

2026-12-12.

## Context and problem statement

[ADR 0018](adr-0018-narrow-live-tools.md) allowed an engineering exercise while
comparative evidence was unavailable. Roadmap 3.3.3 asks which observed
benefits to an individual justify keeping that exercise. The
[comparison](../knowledge-workflows.md#desktop-comparison) now includes a
running Obsidian desktop and a Cabochon project.

## Decision drivers

- A person correcting a figure should be able to recover the edited content
  at the same placement.
- A person using two numeric sources should be able to reuse their values
  without copying numbers out of either source.
- Switching to a separate editor costs a context change. Opening more
  focused editors alone does not justify adoption.

## Options considered

Stop at editable embeds, retain the explicit formula, or expand to automatic
cross-document tools. Both environments completed the four tasks. Obsidian
already supported cost and diagram edits inside the note. Cabochon retained the
same placements on recovery, distinguished pinned from unavailable content and
refreshed a derived value after its source moved. The extra editor transitions
argue for a tool at the selection. The exercise provided no evidence that
background access would help.

## Decision outcome

Keep only the explicitly invoked formula. In the two-source exercise a person
can change a note from 8 to 18 and reuse the diagram's 2. The same relationship
refreshes from 10 to 20 without retyping the diagram value, finding the moved
note again or replacing the output. Revoking either read hides the result. This
concrete reuse warrants the narrow slice. Leave the scope of ADR 0018 unchanged.

## Known risks and limitations

A scripted single-person task establishes feasibility. Human preference, time
saved, plug-in parity and adoption remain unmeasured. The comparison uses a
disposable core-feature vault. The workflows exercise different failure
boundaries and the counts cannot rank the two products.
