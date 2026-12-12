# Design the hosted development track

Status: COMPLETE

## Purpose and scope

Extend [the roadmap](../roadmap.md) with the nine developer outcomes proposed
after the currency exercise. Give an implementer enough information to build
the first slice, identify failure boundaries and reject later investments that
lack evidence. This plan delivers drafts only.

## Constraints

Preserve existing task identifiers, completion states and the shell decision.
Follow [the terms](../terms-of-reference.md) sections 4–8, the
[architecture](../cabochon-design.md) sections 5–12, ADRs 0003, 0004, 0014–0017
and the [currency fixture](../currency-contract-v1.md). Escutcheon remains
declarative. No new executable, package or language choice enters the build.

## Tolerances (exception triggers)

A proposal that grants access on discovery, changes document identity on rebind
or requires a compositor must be revised before delivery. A missing
cross-reference or dependency cycle fails validation.

## Risks

The Rhai comparison is a test adapter. Distinguish it from an installed
language. Keep toolchain selection, isolation and human evaluation explicit
decision points. Avoid coupling phase 6 to completion of the new track.

## Progress

- [x] 2026-12-12. Check the runtime dispatch boundary, authoring prototypes,
  desktop inspector guidance and LanguageKit prior art.
- [x] 2026-12-12. Draft the protocol, workbench, language toolkit and proposal
      record.
- [x] 2026-12-12. Reconcile dependencies and validate Markdown, diagrams and
      links.

## Surprises & discoveries

The broker already validates the call before invoking a closure. The closure
still belongs to its caller. A generic workbench needs a trusted mapping from a
checked declaration to its implementation.

## Decision log

Use phase 7 as an independent track, with explicit dependencies on phases 1–5.
The roadmap skill supplies the task structure. The technical design skill
supplies the contract and verification review. The Firecrawl skill supports
checking prior art.

## Execution and validation

From the repository root, read the [documentation index](../contents.md) and
the four authoring comparisons. Draft an activation sequence and check it with
Nixie. Specify the three designs around a single currency example. Add a
proposed ADR and link all four documents from the index and design. Map each
outcome to observable tasks. Run `make fmt`, `make markdownlint`, `make nixie`,
`make spelling` and `make check-fmt`. Check every new link, dependency and
numbered section. Compare phases 1–6 with the original. Rerun after
corrections. To withdraw the proposal, remove only these new files and their
index, design and roadmap changes together.

## Outcomes & retrospective

The roadmap adds 34 tasks in nine steps. Every task cites an earlier dependency
and a design section. The original phase bodies are unchanged. The
documentation gates passed. The designs remain proposals. No executable
behaviour, new dependency or accepted architectural decision changed.

## Revision note

2026-12-12. Start the documentation plan for the live development proposal.
