# Define the minimum Lapidary scene contract (roadmap 1.0.3)

This ExecPlan (execution plan) is a living document. The sections `Constraints`,
`Tolerances`, `Risks`, `Progress`, `Surprises & discoveries`, `Decision log`,
`Outcomes & retrospective`, `Conformance basis`, and `Verification plan` must
be kept up to date as work proceeds.

Status: IN PROGRESS

On 2026-12-24 the maintainer approved the pending sequencing change (decision
T16) and directed that the remaining proofs and property suites land in this
pull request (decision T17). ADR 0009 stays proposed here. The 1.0.4 plan
accepts it with the cross-target evidence that decision T1 assigns to Burin.

The 2026-12-12 maintainer decision consolidates the implementation assigned to
PR #134, #137–140 and #148–151 into one pull request. The original approved
task scope remains EP-M0a through EP-M3. The consolidated candidate includes
geometry, scenes, exchange, mapping, text, resolution, verification and
architecture guards. The remaining plan work and whole-plan verification still
apply.

## Purpose / big picture

Cabochon is a document-centred application environment modelled on the Graphics
Environment Manager (GEM). GEM split the desktop into an Application
Environment Services (AES) layer for windows, menus, and dialogs, and a Virtual
Device Interface (VDI) for device-independent drawing. Cabochon keeps that
split under four names: Clerestory (the application environment), Escutcheon
(resources), Lapidary (the device-independent scene model, the VDI analogue),
and Burin (the renderer). ADR 0007 makes all four production contracts in
hosted mode, before any Enfilade (object graph) behaviour exists. Roadmap step
1.0 delivers them as four tasks, each with its own ExecPlan:

1. 1.0.3, Lapidary (this plan), which also converts the repository into a
   Cargo workspace and installs the prover tooling the other plans reuse.
2. 1.0.4, Burin (`docs/execplans/1-0-4-burin-output-contract.md`), which
   renders Lapidary scenes. It requires this plan.
3. 1.0.2, Escutcheon (`docs/execplans/1-0-2-escutcheon-resource-format.md`),
   which compiles resources. It requires this plan and can proceed in parallel
   with 1.0.4.
4. 1.0.1, Clerestory
   (`docs/execplans/1-0-1-clerestory-application-contract.md`), which runs
   resource-defined applications. It requires all three.

After this plan, a developer can describe a drawing as a Lapidary scene in
Rust: rectangles, paths, text runs, images, clipping, transforms, layers, hit
regions, embedded scenes, page geometry, and output intent, all measured in
exact physical units. They can save the scene as a version 1 scene document and
load it back unchanged, resolve it into an ordered display list, ask which hit
region lies under a point, compute exactly which areas an edit damages, extract
accessibility geometry, and map scene coordinates to device pixels at any 1/120
display scale. Verus proves the hit-testing, damage, transform-bounds, winding,
and snapping kernels for all inputs; Kani proves the unit and fixed-point
arithmetic safe.

Observable success:

1. `make test` passes, including the new `cabochon-lapidary` property suites
   and `crates/cabochon-substrate-testkit/tests/features/contract.feature`.
2. `make kani` reports every harness `VERIFICATION:- SUCCESSFUL`.
3. `make verus` reports `verification results:: <N> verified, 0 errors`.
4. A doctest on `SceneDocument` builds a scene, encodes it, decodes it, and
   asserts equality; a doctest on `ResolvedScene::hit_test` shows the topmost
   region winning.

Roadmap task 1.0.3's success criterion ("one scene renders consistently to
display, PDF-oriented output, …") needs Burin, so the 1.0.4 plan, not this one,
marks 1.0.3 done (decision T1).

How to read identifiers: `RM-` names a roadmap task, `TDD-` a technical-design
requirement, `TOR-` a terms-of-reference measure, `EP-` a milestone of this
plan, `OB-` a verification obligation, `A-` a trusted external assumption (an
axiom), `C` a constraint, `D` a decision inherited from the reviewed step-level
plan, and `T` a decision made for this task-level plan.

## Constraints

- C1, GEM-derived invariants. `docs/cabochon-design.md` §3 holds. Lapidary is
  the drawing model; no Lapidary type names an Enfilade type, a renderer, or a
  host (ADR 0007, ADR 0008). Later Enfilade integration lives in bridge crates
  (decision D12).
- C2, dependency direction. `cabochon-lapidary` depends on no other Cabochon
  crate, counting normal and build dependency edges (development edges are
  exempt). Every crate's permitted dependencies are an allow-list, so a new
  dependency fails until it is deliberately admitted. `OB-ARCH-DEPS` enforces
  this at crate level and `OB-ARCH-IMPORTS` at module level; each later plan
  adds its crates' rows (decision T13).
- C3, no third-party types in contracts. Lapidary's public API names no
  external crate's items, `serde` included: serialization uses private
  data-transfer types inside the scene-document module (decision T15).
  `OB-ARCH-PUBAPI` enforces this with the `public-api` crate (decision T14).
- C4, integer geometry. Lapidary uses integer English Metric Units (EMU) and
  fixed-point transforms. Lapidary contains no floating-point arithmetic at
  all; float conversion happens only in later plans' named float-boundary
  modules.
- C5, repository lint, safety, and documentation policy. `unsafe_code` stays
  `forbid`; `#[allow]` is never used; lint expectations are tightly scoped and
  reasoned; no `.expect()` or `.unwrap()` outside tests; no source file exceeds
  400 lines. Public items follow the doc-comment rules in
  `docs/documentation-style-guide.md` (`# Parameters`, `# Returns`, `# Errors`,
  and `# Examples` that run as doctests unless they genuinely cannot execute).
- C6, existing contracts. The root package `cabochon`, its binary, and
  `tests/cli_greeting.rs` keep working; every existing contract test under
  `tests/` keeps passing; the `test`, `lint-clippy`, `typecheck`, and `build`
  recipes gain no Cargo invocations or prerequisites; `default-members` is not
  introduced; member crates declare no Cargo features (every gate runs with
  `--all-features`). The root package keeps `rust-version = "1.85"`, and the
  `msrv` CI job (`cargo +1.85.0 check --lib --all-features --locked`) keeps
  passing after the workspace conversion. Development uses the estate LLVM
  configuration. Cranelift is not required for the Rust build process and is
  not part of this plan's acceptance criteria.
- C7, no persisted user-document format. The scene document defined here is a
  Lapidary interchange and test format, not a user-document format, and must
  not be presented as one.
- C8, no proof shortcuts. No `assume`, `admit`, `assume_specification`,
  `#[verifier::external_body]`, `#[verifier(external_body)]`,
  `#[verifier::external]`, or trusted proof bodies. Kani harnesses may use
  `kani::assume` only to state an input domain that the production code also
  checks, naming that check in a comment.
- C9, tests do not mutate the process environment. `clippy.toml` already
  forbids direct `std::env` access.
- C10, library instrumentation only. Lapidary emits no global subscriber or
  recorder.
- C13, use the repository's pinned `prover-tools kani exec` route for Kani.
  Development and Rust build gates use the estate LLVM configuration, with
  parallel rustc frontend threads and `mold` on Linux, as recorded in the
  [Concordat estate ADR](https://github.com/leynos/concordat/blob/main/docs/adrs/adr-0004-cranelift-is-not-part-of-the-rust-build-standard.md).
  The maintainer decision on 2026-12-12 records that Cranelift experiments did
  not show a benefit here. Cranelift is not required for the Rust build process
  and is outside this plan's build requirements. `make kani` remains the
  verification entry point and delegates to the pinned `prover-tools kani exec`
  route. `OB-KANI-COMPAT` checks the configuration positions that this pinned
  tool accepts, independently of any Cranelift selection.

## Tolerances (exception triggers)

- Scope: a milestone needs more than 3,000 net added lines of Rust (excluding
  fixtures and snapshots) or touches more than 60 files.
- Interface: a contract in `Interfaces and dependencies` must change in a way
  that alters the 1.0.4, 1.0.2, or 1.0.1 plans or roadmap tasks 2.1.2 and
  2.1.3. Record the impact on each affected plan before continuing.
- Dependencies: a dependency not listed here is needed, or a listed crate
  must move to a new major or pre-1.0 minor series.
- Proof: a Verus obligation stays unproved after two working days, or appears
  to need a construct banned by C8. Use the named fallback only after approval.
- Spike: S-VERUS rejects its hypothesis, or S-KANI fails. Resolve a failure
  against the pinned LLVM development configuration before continuing.
- MSRV: the `msrv` CI job cannot stay green after the workspace conversion.
- Upstream conflict: evidence contradicts `docs/cabochon-design.md`, an ADR,
  or the roadmap. Set `Status: BLOCKED` and record the proposed deviation.
- Iterations: a red test cannot be turned green after five attempts with
  distinct hypotheses.

## Risks

- Risk: the Verus proofs prove harder than sketched, especially transform
  bounds and winding, which need non-linear arithmetic. Severity: medium.
  Likelihood: medium. Mitigation: small, total, integer-only kernels; each
  obligation names a fallback that needs approval.
- Risk: the proved kernel drifts from the production code. Severity: high.
  Likelihood: medium. Mitigation: prefer a single-source kernel (decision D11),
  decided by S-VERUS; otherwise a spec mirror with a parser-based drift guard
  (`OB-PROOF-MIRROR`).
- Risk: depending on `vstd` in production code ties Lapidary to Verus's dated
  pre-release crates. Severity: medium. Likelihood: high if the single-source
  route is taken. Mitigation: pin the exact release matching
  `tools/verus/VERSION`, bump both together, and keep `vstd` usage inside the
  kernel module.
- Risk: the workspace conversion breaks the Rust 1.85 `msrv` CI job, or the
  Rust-version-aware resolver (resolver 3) prefers older dependency releases
  because the root declares `rust-version = "1.85"`. Severity: medium.
  Likelihood: medium. Mitigation: each member declares its own `rust-version`,
  no lower than the highest among its dependencies; M0 runs the `msrv` command
  locally and checks that `Cargo.lock` selects the newest releases the caret
  requirements allow.
- Risk: Kani 0.67.0 builds Lapidary with its own bundled toolchain
  (`nightly-2025-11-21`), which is older than the repository's pinned nightly.
  Lapidary's code, its `rust-version`, and (on the single-source route) the
  October 2026 `vstd` and `verus_builtin_macros` releases must all compile on
  that toolchain. Severity: medium. Likelihood: medium. Mitigation: S-VERUS and
  S-KANI check exactly this; if `vstd` cannot build under Kani's toolchain,
  fall back to spec mirrors (decision D11) rather than dropping Kani coverage.
- Risk: a later change to the build configuration moves it outside what
  `kani exec` accepts, for example a package-scoped backend override, a
  `.cargo/config.toml` `include`, or a compiler-routing `[env]` entry. Kani
  would then refuse to run, and `make kani` is not part of the routine gates.
  Severity: medium. Likelihood: low. Mitigation: `OB-KANI-COMPAT` runs under
  `make test` and rejects those positions. If a supported configuration causes
  Kani to fail, repair the tool invocation or escalate the incompatibility.
- Risk: backend units bound coordinates below 2^24 / 256 = 65,536 device
  pixels (or points). A surface or page larger than that, or an item far
  outside the visible area, returns `GeometryOutOfRange`. Severity: low.
  Likelihood: low for step 1.0, higher for large documents in roadmap 2.1.
  Mitigation: Burin culls items wholly outside the surface before conversion
  (the 1.0.4 plan); revisit the unit if 2.1 needs larger surfaces.
- Risk: the `syn` import lint cannot see paths inside macro token streams or
  derive arguments, and misses renamed crates unless it reads Cargo's rename
  table. Severity: low. Likelihood: medium. Mitigation: the crate-level
  allow-list is the airtight backstop (a crate that is not a dependency cannot
  be named at all); the lint resolves renames from `cargo metadata`; its
  documentation lists the blind spots.
- Risk: `public-api` 0.52 reads rustdoc JSON through `rustdoc-types` 0.59,
  and the JSON format changes between nightlies, so the pinned nightly may emit
  a format the release rejects. Severity: medium. Likelihood: medium.
  Mitigation: S-PUBAPI checks this in EP-M0a; if the formats disagree, the test
  builds rustdoc JSON with the nightly that `public-api` documents as
  supported, pinned in `tools/public-api/TOOLCHAIN` and installed by
  `make install-build-tools`, and that choice is recorded here.
- Risk: the workspace conversion collides with roadmap task 1.1.3, which owns
  "the workspace crate structure". Severity: medium. Likelihood: medium.
  Mitigation: create only the crates this plan needs and document their
  ownership and reuse policy before code (decision D1).

## Progress

- [x] (2026-10-18) Step-level plan drafted, reviewed by four
  community-of-experts panels, and revised (step plan at commit `616a8fa`).
- [x] (2026-10-22) Reviewer accepted decisions D1, D6, D7, D8, D10, D11, D12,
  D13, and D14 on the step-level plan.
- [x] (2026-10-23) Decomposed the step-level plan into four task-level plans;
  this is the first.
- [x] (2026-10-23) Raised `rust-prover-tools`
  [#206](https://github.com/leynos/rust-prover-tools/issues/206) so that
  `kani exec` can run with a configured development backend.
- [x] (2026-11-04) #206 resolved by `rust-prover-tools`
  [#217](https://github.com/leynos/rust-prover-tools/pull/217); reran the
  S-KANI scenario against `main`, which verified a harness with Cranelift
  configured. This records the historical probe. The current estate backend
  state is reconciled under C13 above.
- [x] (2026-11-04) Reviewer approval of this plan.
- [x] (2026-12-12) Introduce the workspace, proof tool pins, lint and
  dependency checks, behavioural fixture and checked unit constructors.
- [x] (2026-12-12) Record the whole-plan assessment for
  [PR #134](https://github.com/leynos/cabochon/pull/134#issuecomment-7652287926).
  At that point the approved delivery boundary conflicted with the published
  stack, and the plan remained blocked. The seeded negative control replaced
  `Self::scaled(value, 914_400)` with
  `Self::from_emu(value.wrapping_mul(914_400))`. On 1ee3a2f, `make kani`
  detected the removed guard with the excessive-coordinate check at
  `kani.rs:16`, so the negative control passed
  ([evidence](https://github.com/leynos/cabochon/pull/134#issuecomment-7650791917)).
  The rational-oracle parser property
  (`decimal_lengths_match_rational_oracle`) is present in
  `crates/cabochon-lapidary/src/units/tests.rs`. The parser proof and remaining
  production proof obligations remain open.
- [x] (2026-12-12) Maintainer decision: consolidate the Lapidary implementation
  assigned to #137–140 and #148–151 into #134, implementing the original T8
  boundary of one PR for this approved task plan. Replay the remaining stack
  descendants after the consolidated #134 head is validated. The whole-plan
  assessment still records open implementation and production-proof
  obligations. Moving implementation into #134 does not complete milestones.
- [x] (2026-12-12) Maintainer decision: the Rust build process uses the estate
  LLVM standard. Cranelift experiments did not show a benefit for this
  repository, so Cranelift is not a build requirement. This supersedes the
  active Cranelift contingency in C13 and T10. The consolidation implements the
  original T8 boundary. Keep earlier probes and decisions as dated history.
- [x] (2026-12-12) Remove the Cranelift component requirement from rustup,
  local installation and preflight, and Whitaker setup. Preserve LLVM tools,
  frontend and linker checks. Exercise a preflight with only the standard
  components and a failing control with the LLVM tools missing.
- [x] (2026-12-12) Include the inherited print policy from the later Burin
  integration in the scene resolver. Keep the PDF consumer and cross-output
  comparisons in the Burin task. Exercise screen-only ancestors, individual
  labels and printable siblings through the public resolver.
- [x] (2026-12-24) Validate the consolidated #134 candidate locally against the
  EP-M0a through EP-M3 acceptance criteria. Proof refinement is complete, and
  ADR 0009 moves to the 1.0.4 plan (decision T16).
- [ ] Pass the hosted gates and review. The pull request records those results.
- [ ] Replay each dependent PR onto the consolidated stack in dependency order;
  validate each rewritten head before relying on prior CI or review evidence.
- [x] (2026-12-12) Implement signed fixed-point scaling, half-open rectangles,
  checked point transforms and corner bounds. Verify scaling in Kani and the
  mathematical enclosure lemma in Verus. Production refinement remains open.
- [x] (2026-12-12) Exercise the module and public type guards.
  `public-api` 0.53.1 and `rustdoc-json` 0.9.11 accept the repository's pinned
  nightly. The seeded alias and return type are both reported. Private tuple
  decoder signatures also appeared in the generated public view and were
  replaced by private functions.
- [x] (2026-12-24) EP-M0a: workspace, prover tooling, guards, and spikes.
- [x] (2026-12-24) EP-M0b: Kani route and `OB-KANI-COMPAT` under the pinned
      LLVM build
  configuration.
- [x] (2026-12-12) Add retained content, page-local references, print boxes
  and validation with a shared budget across embedded scenes.
- [x] (2026-12-12) Exchange version 1 scenes through private records and
  exercise all six node kinds, output targets and gamut intents.
- [x] (2026-12-24) EP-M1: scene model and scene documents.
- [x] (2026-12-12) Implement display and page projection, exact inverse
  round trips, outward snapping and the explicit antialiasing margin. Verus
  checks the mathematical split, interval and pixel coverage lemmas.
- [x] (2026-12-12) Define baseline-relative text geometry, retained faces
  and the test-only monospace adapter. Exercise grapheme boundaries, visual
  order, missing faces, empty labels and range limits.
- [x] (2026-12-12) Resolve nested placements, clips and text. Check hit
  ordering and winding against independent scanline expectations. Exercise
  damage and accessibility through the public snapshot. Broader edit and
  resolution generators and proof refinement remain open.
- [x] (2026-12-24) EP-M2: resolution, device mapping, hit testing, damage, and
  accessibility nodes.
- [x] (2026-12-12) Add Kani configuration probes, proof hygiene checks,
  the scheduled verification workflow and the Verus semantic models for
  winding, selection and damage. The integrated run reports 28 verified. The
  proof inventory does not imply token correspondence. Keep the production
  refinement gate and ADR 0009 open.
- [x] 2026-12-12. Reproduce the fractional clip and production module
  omissions from the [whole-plan assessment][assessment]. Exercise the public
  resolver and the file collector. Add an executable topmost-hit example.
- [x] (2026-12-24) Reconcile the [proof assessment][proof] with production
  code. Verus verifies the five kernels, the decimal parser and the composed
  mapping from the files that Cargo compiles (decision T17). Add the generated
  resolution, hit, accessibility, damage, clip and exchange suites with class
  counts.
- [x] (2026-12-24) Repin `rust-prover-tools`. The earlier revision expected an
  archive that its publisher had replaced, so `make install-kani` failed.
- [x] (2026-12-24) Rebase onto `main` and adopt its rule against cold builds in
  tests. `make warm-test-builds` now prepares the public API builds, and the
  raised timeout for that suite is gone.
- [x] (2026-12-24) EP-M3: Verus proofs and formal CI workflow. `make verus`
  reports 171 verified and no errors. `make kani` verifies eight harnesses with
  every cover satisfied. The Rust 1.85 checks pass. The formal workflow can
  first run after merge, because GitHub dispatches and schedules only workflows
  on the default branch.

- [x] (2026-12-24) Close the gaps from the [second plan assessment][assessment2]
  and [second proof assessment][proof2]. The snap contract fixes each edge, the
  composed margin is proved, and each invalid length has one proved fault.
  Generated failures are saved and replayed. The damage suite uses independent
  ink.

## Surprises & discoveries

- 2026-12-12. The consolidated LLVM route ran all six Kani harnesses.
  Kani 0.67.0 warned about the unused `unstable.embed-metadata` key. The
  standalone Verus release `0.2026.12.06.d8ac11a` uses Rust 1.100.1 and the
  explicit Z3 path. The repository toolchain did not prevent verification.
- 2026-12-12. In an isolated S-VERUS trial, the same `scale_all` loop and
  `shift_bounds` proof compiled inside Lapidary with `vstd` and
  `verus_builtin_macros` at `0.0.0-2026-12-06-0432`. The workspace tests
  passed, including a negative product rounding down. Kani verified the
  additional one-element probe with the pinned solver. Clippy rejected the
  loop's indexing, casts and non-constant function declaration. This leaves the
  single-source lint criterion open. No proof dependencies or lint exceptions
  were added to the production crate.

- 2026-12-12. A combined symbolic quotient and signed interval comparison
  exceeded the 150-second Kani run budget. Separate the production numerator
  and narrowing checks. Use Verus for the mathematical floor interval, Kani
  witnesses for both results at three display scales and on paper, and an
  independent rational property test for the composed API. CaDiCaL verified the
  production numerator for every displacement on paper and at 100%, 125% and
  200% in 41.8 seconds. Z3 checked both extreme displacements at every scale
  and narrowing over all signed 128-bit inputs. A single exhaustive check of
  the composed quotient remains open. Inverse mapping returns a range error
  because host pointer coordinates can exceed the scene domain.

- Observation: the lint baseline denies `float_arithmetic` and the lossy cast
  lints. Impact: integer geometry is the natural representation and makes the
  Verus obligations tractable (decision D2).
- Observation: `docs/developers-guide.md` says Cabochon is a single crate.
  Impact: EP-M0a rewrites that paragraph and moves the lint tables to
  `[workspace.lints]`.
- Observation: `vstd` and `verus_builtin_macros` are published on crates.io
  with dated pre-release versions (for example `0.0.0-2026-10-18-0147`).
  Evidence: crates.io API, 2026-10-18. Impact: a single-source kernel may be
  feasible (decision D11).
- Observation: `leynos/rust-prover-tools` provides `prover-tools kani install`,
  `kani check-version`, `kani exec`, `verus install`, and `verus run`.
  `kani exec` runs an installed Kani 0.67.0 from the proof package's directory,
  keeps `RUSTC_WRAPPER` (so compile admission still applies), strips the
  Cranelift backend, `mold`, and frontend-thread flags, and rejects
  `--manifest-path`. Kani 0.67.0 is installed on the development host at
  `~/.kani/kani-0.67.0`. Evidence: the tool's `docs/users-guide.md` at commit
  `9c4a27a`, unchanged in these respects at `f70b02f`, and
  `cargo kani --version`. Impact: `make kani` delegates to `kani exec`
  (decision T2).
- Observation: at commit `9c4a27a`, `prover-tools kani exec` refuses any
  `codegen-backend` key in the Cargo configuration of its working directory or
  any parent (`_check_backend` in `rust_prover_tools/kani_release_config.py`:
  "Kani exec cannot prove isolation of Cargo backend configuration"). This
  repository's `.cargo/config.toml` sets `[unstable] codegen-backend = true` and
  `[profile.dev] codegen-backend = "cranelift"`, and `kani exec` also rejects
  `--manifest-path`, so it cannot run here as things stand. Evidence: source
  review on 2026-10-23. Impact: raised upstream as `rust-prover-tools`
  [#206](https://github.com/leynos/rust-prover-tools/issues/206). Superseded by
  the next observation.
- Observation:
  `rust-prover-tools`
  [#217](https://github.com/leynos/rust-prover-tools/pull/217), merged on
  2026-10-30 as `548a454`, classifies `codegen-backend` by position. It accepts
  `[unstable] codegen-backend = true` and string
  `profile.<name>.codegen-backend` selections, and sets
  `CARGO_PROFILE_<NAME>_CODEGEN_BACKEND=llvm` in the Kani child only. It still
  refuses package-scoped backend overrides, unusual profile names, Cargo
  `include`, and a caller-set `CARGO_PROFILE_<NAME>_CODEGEN_BACKEND`. Evidence:
  the tool's source and users' guide at `f70b02f`. Historical impact: the
  2026-11-04 plan retained Cranelift (decision T10), superseded by the
  2026-12-12 maintainer decision recorded above.
- Observation: the tool's own acceptance test does not use this repository's
  whole configuration, so the S-KANI scenario was run directly on 2026-11-04,
  from a throwaway copy of `origin/main` at `222ccf1` with one harness in a
  workspace member. It used `~/.kani/kani-0.67.0`, `f70b02f`, and the
  repository's `.cargo/config.toml` unchanged, including `mold`, `-Zthreads=8`,
  and the `incremental`, `debug`, and `embed-metadata` keys that `main` added
  after the tool's fix. Result: exit 0, `VERIFICATION:- SUCCESSFUL`, with one
  harmless warning that Kani's older Cargo ignores `unstable.embed-metadata`.
  Impact: S-KANI's hypothesis is that this holds on the real crate.
- Observation: `kani exec` requires at least one `--extra-arg`; without one it
  exits 2 with "parameter --extra-arg requires an argument" before starting
  Kani. Evidence: the same probe. Impact: `make kani` passes
  `--extra-arg=--package=cabochon-lapidary`, which the probe's equivalent
  proved works.
- Observation: at `f70b02f`, `prover-tools z3 install` installs the pinned Z3
  4.16.0, which the tool documents as not shipped in the Verus archive.
  `verus run` neither installs Z3 nor sets `VERUS_Z3_PATH`, so the caller must
  do both. `kani install` now takes a pinned, digest-checked prebuilt route for
  Kani 0.67.0 by default (`--compile` selects the source build), and caches
  archives under `.cache/kani`. `--proof-file` may be repeated. Evidence: the
  tool's users' guide and source. Impact: decision T2 and the Make targets.
- Observation: the build-standard contract
  (`tests/build_standard_support/make.rs`) reads only command lines containing
  `cargo` or `whitaker`, and fails a held-out target that runs no Cargo
  command. Impact: the prover targets (`install-kani`, `kani`, `install-verus`,
  and `verus`) all run through `prover-tools`, contain no `cargo` command line,
  and join neither list; `OB-PROVER-TOOLING` covers them instead.
- Observation: pull request #51 gave the root package
  `rust-version = "1.85"` and an `msrv` CI job; pull request #65 moved ADRs to
  `docs/adrs/adr-nnnn-title-slug.md`. Impact: constraint C6 protects the MSRV
  job, and this plan's ADR is ADR 0009 under `docs/adrs/`.

## Decision log

- 2026-12-12. For the rest of EP-M2, use signed crossings per contour,
  half-open clip rectangles and a shared subdivision budget. Compute
  transformed control hulls independently of the approximation used by hit
  testing. Match unchanged paint prefixes and suffixes by direct equality,
  avoiding a separate interning pass when only aligned pairs are compared.
  Verify with the independent scanline oracle, scene scenarios and the
  workspace gates. Keep formal refinement obligations in EP-M3.

- 2026-12-12. EP-M2 text. Keep font bytes, collection index and glyph
  clusters in the layout result's scene-local namespace. Preserve an empty run
  as one caret with no ink. Check UTF-8 offsets and availability of each used
  face before handing glyphs to output adapters. The deterministic fake uses
  extended graphemes, reversing their order for a right-to-left run. Compare
  stops to generated logical boundaries, exercise missing fonts and range
  errors, and run `cargo test -p cabochon-substrate-testkit --test text` before
  the workspace gates. Mixed direction and real outlines remain Burin
  obligations.

Inherited decisions from the reviewed step-level plan. Those the reviewer
accepted on 2026-10-22 say so; the rest were proposed in the step plan and are
approved with this plan.

- Decision D1 (accepted 2026-10-22): create the substrate crates as Cargo
  workspace members under `crates/` now, keeping the root package `cabochon`.
  Roadmap 1.1.3 keeps the Enfilade, runtime, storage, and portal crates. Each
  task plan creates its own crate; this one converts the workspace and creates
  `cabochon-lapidary` and `cabochon-substrate-testkit`.
- Decision D2: Lapidary measures length in integer EMU (`i64`, 914,400 per
  inch, 12,700 per point, 36,000 per millimetre, 9,525 per 96-dpi reference
  pixel), bounded to ±2^47, and transforms with a 16.16 fixed-point linear part
  plus an EMU translation. Transform application is checked; a result outside
  the EMU domain is a `GeometryOutOfRange` error. Decimal lengths such as
  `10.5pt` parse exactly or are rejected. Prior art: Office Open XML DrawingML
  (EMU) and FreeType's `FT_Matrix` (16.16). Recorded as ADR 0009.
- Decision D9: Lapidary owns resolution, in scene space, into a
  `ResolvedScene`; it also owns hit testing, damage, accessibility-node
  extraction, and the `DeviceMapping`. Text shaping enters through a
  Lapidary-owned `TextLayout` port that Burin implements; Lapidary's own tests
  use a deterministic fake.
- Decision D10 (accepted 2026-10-22): screen output uses a 96-dpi reference
  pixel scaled by the device scale in 1/120 units, as in Wayland's
  `wp_fractional_scale_v1`. Snapping snaps edges, not sizes.
- Decision D11 (accepted 2026-10-22, including the production dependency on
  `vstd` if the spike succeeds): prove the kernels from a single source if
  S-VERUS succeeds; otherwise use spec mirrors with a drift guard. Kernels are
  total functions with no preconditions.
- Decision D12 (accepted 2026-10-22): substrate crates never depend on
  Enfilade; integration lives in bridge crates.
- Decision D16: image resources are stored encoded (PNG only in step 1.0) with
  a declared pixel size and a digest; Burin decodes them.
- Decision D17: a scene may embed another scene through `Node::Subscene`;
  resolved items, hit results, and accessibility nodes carry a `NodePath`.
  `OpaqueOrigin` is a bounded, opaque label, not an Enfilade type.
- Decision D20: assertion style. `googletest` matchers for structural and
  semantic assertions, `pretty_assertions::assert_eq!` for whole-value
  equality, and `insta` only for stable, reviewer-useful summaries. `#[gtest]`
  is placed before `#[rstest]`.

Decisions made for this task-level plan:

- Decision T1: decompose step 1.0 into four task plans, implemented in the
  order 1.0.3, then 1.0.4 and 1.0.2 (in either order or in parallel), then
  1.0.1. Roadmap ticks follow proof of each success criterion: the 1.0.4 plan
  marks 1.0.3 and 1.0.4 done; the 1.0.1 plan marks 1.0.2 and 1.0.1 done.
  Rationale: 1.0.3's criterion is cross-target rendering, which only Burin can
  show, and 1.0.2's is the hello-window application, which needs Clerestory.
  Date: 2026-10-23.
- Decision T2: use `rust-prover-tools` for both provers. `make install-kani`
  runs `prover-tools kani install` (reading `tools/kani/VERSION`, pinned to
  0.67.0, the release `kani exec` is qualified for); `make install-verus` runs
  `prover-tools verus install` and
  `prover-tools z3 install --install-dir .verus/z3`, a stable path that does
  not depend on the Z3 version the tool pins. `make verus` runs
  `prover-tools verus run` with `VERUS_Z3_PATH` set to that binary. If a later
  proof entry point is needed, the recipe repeats `--proof-file`; the tool
  verifies each file in turn and stops at the first failure. `make kani` runs
  `prover-tools kani check-version` and then `prover-tools kani exec` with
  `--installation "$(KANI_INSTALLATION)"`, `--cwd crates/cabochon-lapidary`, and
  `--extra-arg=--package=cabochon-lapidary`, because `kani exec` requires an
  extra argument and the package selector is the one that adds no behaviour.
  Rationale: the tool owns version pinning, checksums, toolchain selection,
  compile admission, and isolation from the development flags. A handwritten
  `cargo kani` route run from outside the checkout was considered and rejected
  under constraint C13. Date: 2026-10-23.
- Decision T10 (reviewer direction, 2026-10-23; updated 2026-11-04): the
  historical decision prioritized Kani while retaining Cranelift after the
  `rust-prover-tools`
  [#206](https://github.com/leynos/rust-prover-tools/issues/206) issue was
  resolved by [#217](https://github.com/leynos/rust-prover-tools/pull/217).
  This records the earlier decision and probe only. Its active Cranelift
  preference and removal contingency were superseded by the maintainer decision
  dated 2026-12-12 below.
- Decision T10 amendment (maintainer decision, 2026-12-12): the experiments
  found no benefit from Cranelift for this repository. The Rust build process
  uses the estate LLVM standard. Cranelift is not required and no Cranelift
  removal contingency, ADR 0013, or revisit issue is part of this plan.
- Decision T13 (reviewer direction, 2026-10-23): enforce the architecture
  mechanically, at three levels, with checkers that are themselves tested.
  Crate level: `OB-ARCH-DEPS` uses allow-lists of permitted dependencies per
  crate rather than deny-lists, because deny-lists go stale (the lesson of
  `leynos/wildside`'s architecture lint, whose lists missed nine dependencies).
  Lint inheritance: `OB-ARCH-LINTS` checks every member inherits the workspace
  lints and proves the key lints fire. Module level: `OB-ARCH-IMPORTS` is a
  `syn`-based import lint, modelled on `leynos/wildside`'s
  `tools/architecture-lint` but written as a contract test and driven by
  per-module allow-lists, which confines each third-party crate to the module
  that adapts it and float-lint expectations to the named float-boundary
  modules. Guard quality, following `leynos/statelet` pull request #137: each
  checker separates a pure rule evaluator, tested on fixtures with seeded
  violations, from the adapter that reads Cargo metadata or files; a failure to
  read inputs is reported separately from a rule violation; and every violation
  message carries a repair hint. This plan builds the checkers with the rows
  for the root package, Lapidary, and the testkit; the 1.0.4, 1.0.2, and 1.0.1
  plans add their crates' rows. Date: 2026-10-23.
- Decision T14 (reviewer direction, 2026-10-23): enforce constraint C3 at the
  type level with the `public-api` crate. `OB-ARCH-PUBAPI` builds each contract
  crate's rustdoc JSON with `rustdoc-json`, lists its public items with
  `public-api`, and rejects any item that names an external crate outside the
  crate's public allow-list. The rustdoc JSON format is unstable, so S-PUBAPI
  checks that the pinned `public-api` release accepts the pinned nightly's
  output. Date: 2026-10-23.
- Decision T15 (reviewer direction, 2026-10-23): Lapidary's domain types carry
  no `serde` derives. The scene-document module owns private data-transfer types
  (`document::wire`) that derive `Serialize` and `Deserialize`, and converts
  between them and the domain types; `serde`, `serde_json`, and `base64` are
  confined to that module by `OB-ARCH-IMPORTS`. Rationale: the domain stays
  independent of its serialization format (the coupling `leynos/corbusier`
  issue #77 flagged), and the scene document can evolve its encoding without
  touching the model. Cost: a second set of types and their conversions,
  covered by `OB-LAP-ROUNDTRIP`. Date: 2026-10-23.
- Decision T8: one pull request per task plan, replacing the step plan's
  decision D18 (one stacked pull request per milestone), following the
  reviewer's direction on 2026-10-23 to review and merge these plans first and
  implement each in its own pull request. Milestones remain commit-level
  plateaus within that pull request. Date: 2026-10-23.
- Decision T8 implementation (maintainer decision, 2026-12-12): consolidate
  the Lapidary implementation from #137–140 and #148–151 into #134, satisfying
  T8's one-PR-per-plan boundary for this task. Replay and validate dependent
  stack PRs after the consolidated head is complete. The plan's implementation
  and verification scope is unchanged.
- Decision T9: ADR numbers are reserved by this decomposition: 0009 for this
  plan, 0010 for the 1.0.2 plan, 0011 for the 1.0.4 plan, 0012 for the 1.0.1
  plan. Any other pull request needing an ADR takes 0014 or later. The
  historical reservation of ADR 0013 for a Cranelift contingency is superseded
  by the 2026-12-12 T10 amendment. Date: 2026-10-23.
- Decision T3: the checked integer conversion from EMU to backend units
  (1/256 device pixel, or 1/256 point for PDF, each bounded below 2^24 so a
  later `f32` cast is exact) lives in Lapidary as
  `DeviceMapping::to_backend_units` and `PageMapping::to_page_units`, proved by
  Kani (`OB-LAP-BACKEND`). Burin keeps only the cast. Rationale: Kani then
  checks a small, dependency-free crate rather than Burin's rendering stack.
  Date: 2026-10-23.

- Decision T16 (maintainer decision, 2026-12-24): accept ADR 0009 in the 1.0.4
  plan, with the cross-target evidence. Rationale: the ADR's supporting
  evidence includes cross-target rendering, which decision T1 assigns to Burin,
  so EP-M3 could not satisfy both. The production proofs stay in this plan.
- Decision T17 (maintainer decision, 2026-12-24): complete the remaining proofs
  and property suites in this pull request instead of deferring them. The
  single-source route of decision D11 holds. The earlier trial failed Clippy on
  indexing, casts and `const` functions; checked access and checked Euclidean
  division satisfy both tools without any lint expectation.
- Decision T18 (2026-12-24): strengthen two obligations by moving them to Verus.
  `OB-LAP-UNITS` proves the parser for text of any length instead of using Kani
  up to 24 characters. `OB-LAP-BACKEND` proves the composed conversion for
  every position and scale, which the separate Kani harnesses did not. Kani
  keeps the constructors, the fixed-point floor and an independent check of the
  cutoff.
- Decision T19 (2026-12-24): specify the clip policy. Corners round to integer
  EMU, and paint and hits share them. Axis-aligned clips cover their exact
  image and overlap neighbours by at most one EMU. Other corners move by less
  than two EMU on each axis, and membership within that distance is
  unspecified. This answers the shared-edge question from the
  [clip assessment](https://github.com/leynos/cabochon/pull/134#issuecomment-7660464361).
- Decision T20 (2026-12-24): accept Z3 as the solver for `OB-LAP-FIXED`. CaDiCaL
  exceeded its budget, and Z3 proves the same unbounded statement.
- Decision T21 (2026-12-24): compare paint operations by direct equality instead
  of interning them. Only aligned pairs are compared, so keys would add work
  and a second notion of equality to verify.
- Decision T22 (2026-12-24): share one module between the public API test and an
  example program that `make warm-test-builds` runs first. Rationale: identical
  settings keep Cargo's fingerprints equal, so the timed test reuses the
  compiled dependencies. The test fails with an instruction if Cargo compiles
  any dependency. That check exposed two rebuilds under coverage: the tool
  moves Cargo's build directory, and the CI action removes the backend
  selection. The shared module therefore fixes those settings itself.
- Decision T23 (2026-12-24): make the order of length faults part of the
  contract. An excessive whole part is out of range, then a remainder is
  inexact, then an excessive total is out of range. The parser already behaved
  this way, but its specification accepted either fault where both applied.

## Outcomes & retrospective

Production code now contains the proved kernels, so no model can drift from it.
Two choices made this practical. Type invariants on `Emu` and `Rect` removed
range preconditions from every kernel. Restricting kernels to checked slice
access and checked Euclidean division kept Clippy and Verus satisfied by the
same text.

Independent interpretation found no production defect. It did require a stated
clip policy, because rounding at a sheared edge had no specified result.

## Context and orientation

At approval, the repository held one Rust package, `cabochon`, with
`src/lib.rs` and `src/main.rs`. The workspace now also contains
`cabochon-lapidary` and `cabochon-substrate-testkit`. Tests under `tests/`
check the build standard, dependency boundaries and prover tooling.

Governing documents: `docs/cabochon-design.md` §3 (GEM-derived invariants),
§7.1, §8.3 (Lapidary), §8.9, and §13.1 (VDI conformance tests);
`docs/adrs/adr-0007-make-the-gem-substrate-a-production-boundary.md`;
`docs/adrs/adr-0008-keep-enfilade-out-of-rendering-authority.md`;
`docs/adrs/adr-0002-keep-the-hosted-runtime-independent-of-the-shell.md`;
`docs/adrs/adr-0004-require-interoperable-authoring-paths.md`;
`docs/context.md` (Lapidary, Surface, Workstation); and `docs/roadmap.md` task
1.0.3.

Build and quality gates live in `Makefile`. `make check-fmt` checks Rust and
Markdown formatting, `make lint` runs rustdoc, Clippy, and Whitaker, and
`make test` runs `cargo nextest` with
`--workspace --all-targets --all-features` and then the doctests, so new member
crates join every gate automatically. For development, `.cargo/config.toml`
selects LLVM, eight parallel rustc frontend threads and the pinned `mold`
linker on Linux. Cranelift experiments found no benefit for this repository,
and Cranelift is not required for the Rust build process. The pinned
`prover-tools kani exec` runs with the current repository configuration.
Compilation passes through a shared admission queue (`build-limits-rustc`). A
build may wait for a slot.

Terms:

- EMU (English Metric Unit): an integer length; 914,400 EMU make one inch.
- Fixed16: a signed 16.16 fixed-point number in an `i32`; 65,536 is 1.0.
- Scene: a Lapidary tree of groups, shapes, text runs, images, hit regions,
  and embedded scenes, with page geometry, layers, and an output intent.
- Scene space: the scene's coordinate system, in EMU.
- Device mapping: the translation and 1/120 scale relating scene space to
  device pixels.
- Resolved scene: the ordered, flattened display list produced from a scene;
  each item carries its path, composed transform, effective clip, and
  conservative integer bounds.
- Damage: the scene-space rectangles that must be redrawn after a change.
- Spec mirror: a Verus copy of a production function, kept identical to it by
  a drift-guard test.

Skills to load: `execplans`, `rust-router` (then `rust-types-and-apis`,
`rust-errors`, and `arch-crate-design`), `hexagonal-architecture`,
`rust-unit-testing`, `proptest`, `kani`, `verus`, `rust-verification`,
`arch-decision-records`, `nextest`, `en-gb-oxendict-style`, and
`codegraph-mcp`. References: `docs/rust-testing-with-rstest-fixtures.md`,
`docs/reliable-testing-in-rust-via-dependency-injection.md`,
`docs/rust-doctest-dry-guide.md`,
`docs/complexity-antipatterns-and-refactoring-strategies.md`, and
`docs/documentation-style-guide.md`. The prover tool's own guide is
`docs/users-guide.md` in `leynos/rust-prover-tools`; the Verus on-ramp is in the
`verus` skill's `references/project-on-ramp.md`.

## Conformance basis

Upstream artefacts at `main` commit `0de2b57`: `docs/terms-of-reference.md`,
`docs/cabochon-design.md` version 0.2, ADRs 0002, 0004, 0007, and 0008, and
`docs/roadmap.md`. Traced items: `RM-1.0.3`; `TDD-INV-2` and `TDD-INV-5`
(design §3); `TDD-LAP` (§8.3); `TDD-PRES` (§8.9); `TDD-VDI-RT` and
`TDD-VDI-INVAL` (§13.1).

```plaintext
RM-1.0.3 -> TDD-LAP, TDD-VDI-RT -> EP-M1 -> cabochon-substrate-testkit/tests/{document,generated}.rs, OB-LAP-ROUNDTRIP
RM-1.0.3 -> TDD-LAP (hit regions) -> EP-M2, EP-M3 -> OB-LAP-WINDING, OB-LAP-HIT, OB-LAP-RESOLVE
RM-1.0.3 -> TDD-VDI-INVAL (semantic half) -> EP-M2, EP-M3 -> OB-LAP-DAMAGE, OB-LAP-SNAP
RM-1.0.3 -> TDD-PRES -> EP-M2 -> OB-LAP-A11Y, OB-LAP-BACKEND (consumed by the 1.0.4 plan)
TDD-INV-5, ADR-0007, ADR-0008 -> EP-M0a -> OB-ARCH-DEPS, OB-ARCH-LINTS, OB-ARCH-IMPORTS, OB-ARCH-PUBAPI
```

The pixel half of `TDD-VDI-INVAL`, cross-target parity, and the roadmap tick
for 1.0.3 belong to the 1.0.4 plan.

## Verification plan

Verus is used for five small integer kernels whose correctness must hold for
scenes of any size, and on which Clerestory (pointer routing) and Burin
(redraw) rely: transform bounds, polygon winding with its bounding-box
prefilter, topmost hit scanning, damage soundness, and device snapping.
Rectangle algebra appears only as supporting lemmas, valued mainly for overflow
freedom. Kani covers bounded arithmetic safety: unit conversion, decimal
parsing, fixed-point overflow and floor identity, and backend-unit conversion.
Everything else uses example, parameterized, property, behavioural, and
snapshot tests.

Proof and test relate explicitly. Verus establishes the kernels' properties for
all inputs. Single-source compilation (or the drift guard) ties the proved code
to the production code. Property tests then check through the public API that
resolution produces the inputs the theorems are about (`OB-LAP-RESOLVE`) and
that the production kernels behave as proved (an executable twin of each
theorem). The link from damage, which is about bounds, to real pixels is the
1.0.4 plan's `OB-BUR-LOCALITY`.

Non-vacuity mechanics: proptest has no built-in classification, so suites whose
non-vacuity depends on case classes run through a manual
`proptest::test_runner::TestRunner` with a fixed seed, accumulate per-class
counters, and assert minimum counts after the run. Generators construct
important classes directly. Budgets: 256 cases per suite; regression files under
`proptest-regressions/` are committed; `PROPTEST_CASES` may raise budgets for
deep runs.

Axioms: `A-VERUS` (the pinned Verus and its Z3 solver are sound, and, on the
single-source route, `verus_builtin_macros` erases only ghost code) and
`A-KANI` (Kani 0.67.0 is sound for the harnessed code).

### Obligations

`OB-LAP-UNITS`, exact and checked units. For every `i64` input, each `Emu`
constructor (`from_points`, `from_millimetres`, `from_inches`,
`from_reference_pixels`) returns the exact product when it lies within
±`Emu::LIMIT` (2^47) and `LengthOutOfRange` otherwise; `Emu::from_emu` applies
the same range check to a raw count; `Emu::parse` accepts a decimal with suffix
`pt`, `mm`, `in`, or `px`, or an integer with suffix `emu`, exactly when the
value is a whole number of EMU in range, and otherwise returns `InexactLength`
or `LengthOutOfRange`. `Display` always writes `<n>emu`, because one EMU has no
finite decimal form in the other units and transforms can produce such values.
No panic or overflow. Method: Kani (exhaustive for the constructors), Verus
(`parse`, for text of any length, decision T18), named boundary cases, and a
property test over the whole domain that `parse(e.to_string()) == e`, including
`e = 1`. Artefacts: `crates/cabochon-lapidary/src/units/kani.rs` (behind
`#[cfg(kani)]`) and `src/units/tests.rs`. Red step: the harness runs first
against an unchecked multiply, and Kani reports the overflow. Non-vacuity:
`kani::cover!` both outcomes and the boundaries; seeded fault `wrapping_mul`
must fail.

`OB-LAP-FIXED`, fixed-point application. `Fixed16::apply(c, e)` computes
`floor(c × e / 2^16)` with an `i128` intermediate and an arithmetic right shift
(never `/`, which truncates towards zero), never overflows for any `c` and any
in-domain `e`, and satisfies `r × 2^16 ≤ c × e < (r + 1) × 2^16`. Method: Kani
with Z3 4.16.0 and a per-harness timeout. The CaDiCaL timeout is recorded in
`Artefacts and notes`. Monotonicity is left to Verus. Non-vacuity: covers for
negative, zero, and positive coefficients; seeded fault `/` must break the
floor identity for negative products.

`OB-LAP-BACKEND`, backend-unit conversion (decision T3). For every in-domain
point and mapping, `DeviceMapping::to_backend_units` computes 1/256 device
pixels in `i128` and returns them as `i32` exactly when their magnitude is
below 2^24, and `GeometryOutOfRange` otherwise; `PageMapping::to_page_units`
does the same for 1/256 points. Every returned value is therefore exactly
representable as `f32`. Method: Verus for every position and scale (decision
T18), with Kani at the cutoff. Non-vacuity: covers for both outcomes at 100%,
125%, and 200% scale; seeded fault: a bound of 2^25 must fail.

`OB-LAP-XFORM-BOUNDS`, transformed bounds are sound for the exact image. For
every rectangle `r` and transform `t` whose result is in range,
`transform_bounds(t, r)` returns `[min, max)` such that for every point `p` in
`r`, `2^16 × min.x ≤ xx × p.x + xy × p.y + 2^16 × tx < 2^16 × max.x` (and
likewise for `y`); containment of the floored `apply(t, p)` follows. The
function evaluates the four inclusive corners, floors the minimum exact image,
takes one more than the floor of the maximum, and returns `GeometryOutOfRange`
when a value leaves the domain. Lemma sketch: each output coordinate is a sum
of two terms, each monotone in one input with direction set by the
coefficient's sign, so extremes over a rectangle occur at corners; flooring the
minimum and adding one to the floored maximum yields a half-open interval
containing every exact image. Method: Verus; fallback (needs approval) Kani
bounded to ±2^20 plus a full-domain property test. Non-vacuity: witnesses with
mixed-sign coefficients; seeded fault: evaluating two corners only must fail.

`OB-LAP-WINDING`, polygon coverage and prefilter soundness.
`polygon_covers(poly, p)` computes the non-zero winding number with half-open
crossings (`a.y ≤ p.y < b.y` or `b.y ≤ p.y < a.y`) and a strict left-of-edge
test using exact `i128` cross products. If `p` lies outside the vertex bounds
(half-open), the winding is zero, and a polygon built from an axis-aligned
rectangle covers `p` exactly when `rect_contains` does. Lemma sketch, with
`s(v) = [v.y ≤ p.y]`: (1) cancellation, each edge contributes `s(a) − s(b)` and
these sum to zero round a closed polygon; (2) right side, edges with both
endpoints at `x ≤ p.x` are never counted; (3) left side, if both endpoints
satisfy `x > p.x` every crossing is counted with its sign, so the winding
equals the cancelling sum; (4) scanline, no edge crosses when `p.y` lies outside
`[min.y, max.y)`; (5) rectangle equivalence. Coordinates below 2^62 keep cross
products exact; EMU's 2^47 bound satisfies this. Method: Verus
(`nonlinear_arith` on `(b.x − a.x)(p.y − a.y) − (p.x − a.x)(b.y − a.y)`), plus
a property test against an independent oracle using exact rational crossing
x-coordinates. Non-vacuity: constructed points on edges and vertices, scanlines
through vertices, horizontal edges, a bow tie, and a pentagram (winding 2);
seeded fault: the even-odd rule must fail on the pentagram.

`OB-LAP-HIT`, topmost hit testing. For a resolved hit list `h` in painting
order and scene point `p`, the integer-only hit kernel returns `Some(i)`
exactly when `i` is the greatest index with `covers(h[i], p)`, and `None` when
none covers `p`. The public `ResolvedScene::hit_test` returns `h[i]`'s
`HitPath` for that `i`, and `None` otherwise; the property test checks this
mapping at the public boundary, because the Verus proof covers only the kernel.
`covers` requires `p` in the effective clip (a rectangle intersected with a
sequence of polygons, all of which must cover `p`) and in the entry's polygon.
Lemma sketch: the reverse scan's invariant is that no later entry covers `p`;
skipping on bounds is sound by `OB-LAP-WINDING`; clip intersection is
conjunction. Method: Verus; a property test against a scan-everything oracle
using the independent winding oracle; named cases for nested clips, rotated
transforms, overlaps, embedded scenes (path-valued results), and edges.
Non-vacuity: at least 20% of cases with two or more covering regions and 10%
with clip-excluded hits; seeded fault: dropping the clip check must fail both
the proof and the property. Red step: the oracle property fails against a
forward scan.

`OB-LAP-DAMAGE`, damage soundness. For resolved scenes `old` and `new` and
`D = damage(old, new)`, every point outside `D` is covered by the same paint
items, in the same order, in both scenes. Algorithm: compare items by full
equality over path, transform, clip, and paint (decision T21); find the longest
common prefix `pre`, then the longest common suffix `suf` with
`pre + suf ≤ min(old.len, new.len)`; add the bounds of every item in both
middles to `D`. Lemma sketch: filtering distributes over concatenation; for `q`
outside `D` no middle item covers `q`; prefix and suffix items are equal.
Method: Verus; property tests over generated edits (insert, remove, move,
recolour, retransform, layer visibility) checking identical scenes give empty
damage, a single insertion damages exactly its bounds, and an executable twin
of the theorem for random points outside `D` biased to its edges. Non-vacuity:
counters for each edit kind; seeded faults: omitting removed items must fail;
overlapping prefix and suffix must fail on `old = [A, A]`, `new = [A]`.

`OB-LAP-SNAP`, snapping covers damage. `m.snap_out(d)` floors minimum edges and
ceils maximum edges, and adds no margin. `PixelRect::dilated_by_one` adds the
one-pixel margin that covers antialiasing, so callers state that margin
explicitly. For every rectangle `d` and mapping `m`, every device pixel
intersecting `d` lies in `m.snap_out(d)`, and every device pixel intersecting
`d` dilated by one device pixel lies in `m.snap_out(d).dilated_by_one()`.
Method: Verus. Non-vacuity: witnesses at 100%, 125%, 150%, and 200%; seeded
faults: rounding both edges to nearest must fail, and using `m.snap_out(d)`
alone must fail the second clause.

`OB-LAP-RESOLVE`, resolution produces the theorems' inputs. Items are in
painting order; transforms compose ancestors'; effective clips intersect
ancestors'; bounds contain every flattened vertex, the stroke outset (half the
width times the larger of the mitre limit and 1.5, which exceeds the square-cap
factor √2), glyph ink bounds, and image footprints; hidden layers are absent;
embedded scenes contribute namespaced paths; resolution is deterministic.
Method: a property test against a naive recursive oracle, plus named cases.
Non-vacuity: thick strokes with sharp mitre joins, rotated nested clips,
embedded scenes reusing identifiers; seeded fault: ignoring the mitre extension
must fail.

`OB-LAP-A11Y`, accessibility nodes. `ResolvedScene::accessibility_nodes()`
returns one node per text run and per annotated group, with bounds equal to the
resolved bounds, a role from the annotation (or `Text`), the annotation's label
or the run's text as its name, and children nested by the group-span index in
painting order. Property test plus an `insta` snapshot of a fixed sample scene.

`OB-LAP-ROUNDTRIP`, scene documents. For every valid scene,
`SceneDocument::decode(encode(s)) == s`; an unknown major version is rejected
with `UnsupportedVersion`. Method: property test over generated scenes (depth
up to 4, up to 24 nodes, every node kind, layers, nested clips and transforms,
left-to-right and right-to-left runs, PNG images up to 16 by 16 pixels, every
output and colour intent), an `insta` snapshot of one canonical document, and
named unhappy cases. Non-vacuity: counters for every node kind and intent;
seeded fault: skipping the hit-region tag must fail.

`OB-LAP-VALID`, validation rejects duplicate node identifiers within one scene,
dangling image or layer references, coordinates outside the domain, degenerate
transforms (zero determinant), oversized image bytes, and opaque origins longer
than 64 bytes. Parameterized unhappy cases plus a property test that generated
valid scenes pass.

Architecture guards (decision T13). Every checker below follows the same shape:
a pure evaluator over plain data (rules plus observations) returns sorted
violations, each with a repair hint; a thin adapter gathers the observations
(Cargo metadata, source files, rustdoc JSON) and reports a failure to gather
them as an input error, never as a rule violation. The evaluators are
unit-tested with rstest fixtures, including one seeded violation per rule kind
that must be rejected for the intended reason, and a clean fixture that must
pass. The rule table lives in one module, `tests/architecture/ownership.rs`, so
each later plan adds rows rather than code, and `docs/developers-guide.md`
documents them.

`OB-ARCH-DEPS`, crate-level allow-lists.
`tests/substrate_dependency_contract.rs` runs
`cargo metadata --offline --locked` and checks every workspace crate's normal
and build dependency edges, matched by real package name so a renamed,
optional, or target-specific dependency cannot hide, against that crate's
allow-list. Rows in this plan: the root package `cabochon` may depend on
nothing; `cabochon-lapidary` may depend on `serde`, `serde_json`, `base64`, and
`thiserror` (plus `vstd` and `verus_builtin_macros` on decision D11's
single-source route); `cabochon-substrate-testkit` may depend on any Cabochon
crate and on test-only libraries, and no production crate may depend on it
through a normal or build edge. Every crate is also checked against a
forward-looking deny-list: no dependency whose name contains `enfilade`,
`runtime`, or `portal`. Non-vacuity: the contract asserts each expected edge
exists, so an empty metadata read cannot pass, and a seeded fixture adding an
unlisted dependency must fail with a repair hint naming the allow-list row.

`OB-ARCH-FEATURES`, the existing `the_crate_declares_no_features` test in
`tests/workflow_suite_contract.rs` is extended to every workspace member.

`OB-ARCH-LINTS`, lint inheritance and lint probes.
`tests/lint_policy_contract.rs` asserts that every workspace member's manifest
declares `[lints] workspace = true` and no local `[lints.*]` table, so no crate
can silently drop the lint baseline. A probe test, modelled on
`leynos/wildside`'s `environment_policy_lint.rs`, copies a tiny probe crate from
`tests/fixtures/lint-probe/` into a temporary directory, generates its
`[lints]` tables from the root `Cargo.toml`'s `[workspace.lints]` and copies
`clippy.toml`, and runs `cargo +<pinned nightly> clippy` on it (through compile
admission). A violating probe (float arithmetic, a lossy cast, `std::env::var`,
and `unsafe`) must be rejected with each expected lint named; a clean control
probe must pass. This proves the policy fires, not merely that it is configured.

`OB-ARCH-IMPORTS`, module-level import allow-lists.
`tests/architecture_import_contract.rs` walks each workspace crate's `src/` with
`cap_std`, parses every file with `syn` (features `full` and `visit`), and
collects every path (in `use` trees and in expressions, types, and patterns)
whose first segment names an external crate, resolving renamed crates through
`cargo metadata`. Items under `#[cfg(test)]` and files under `tests/` are
exempt. Each crate's rules map module path prefixes to the external crates they
may name, and to the sibling modules they may not import; a crate not named in
a module's allow-list is a violation. The same walk rejects `#[expect(...)]`
attributes for `clippy::float_arithmetic`, `clippy::cast_precision_loss`,
`clippy::cast_possible_truncation`, `clippy::cast_possible_wrap`,
`clippy::cast_sign_loss`, or `clippy::lossy_float_literal` outside the crate's
named float-boundary modules (constraint C4). Rows in this plan: in Lapidary,
`serde`, `serde_json`, and `base64` only under `document` (decision T15),
`vstd` and `verus_builtin_macros` only under `kernel`, and `thiserror`
anywhere; Lapidary has no float-boundary module, so any float-lint expectation
fails. Blind spots, documented in the developers' guide: paths inside macro
token streams and derive arguments; the crate-level allow-list backstops them.
Non-vacuity: seeded fixtures (an out-of-module `serde` import, a qualified
`serde_json::to_string` call without a `use`, a renamed crate, and a stray
float expectation) must each fail.

`OB-ARCH-PUBAPI`, public API allow-lists (decision T14).
`tests/public_api_contract.rs` builds each contract crate's rustdoc JSON with
`rustdoc-json` and lists its public items with `public-api`, then rejects any
item whose rendered tokens name an external crate outside the crate's public
allow-list. Row in this plan: `cabochon-lapidary` may name only `std`, `core`,
and `alloc`. Non-vacuity: a seeded fixture crate exposing
`pub type Leak = serde_json::Value;` and a public function returning a `serde`
type must both fail, which also proves type aliases are caught.

`OB-PROOF-MIRROR`, proof hygiene. `tests/verus_mirror_contract.rs` asserts that
proof sources contain no construct banned by C8, that each kernel region sits
inside `verus!` with an `ensures` clause, and (from EP-M3) that at least five
kernel regions exist. On the spec-mirror fallback it also parses both copies
with `proc-macro2`, erases ghost syntax by a documented rule (remove `requires`,
`ensures`, `decreases`, and loop `invariant` clauses and `proof { ... }`
blocks), and asserts token identity.

`OB-PROVER-TOOLING`, prover tooling contract.
`tests/prover_tooling_contract.rs` checks that `tools/kani/VERSION`,
`tools/verus/VERSION`, `tools/verus/SHA256SUMS`, and
`tools/rust-prover-tools/REF` are well formed; that the `install-kani`, `kani`,
`install-verus`, and `verus` recipes delegate only through `$(PROVER_TOOLS)`
and contain no `curl`, `unzip`, `sha256sum`, or `cargo kani`; and, with a
recording fake passed as `PROVER_TOOLS_CONTRACT_TEST=1 PROVER_TOOLS=<fake>` on
the `make` command line, that `make kani` issues exactly
`kani check-version --repo-root .` and then `kani exec` with
`--installation <path>`, `--cwd crates/cabochon-lapidary`, and
`--extra-arg=--package=cabochon-lapidary`; that `make install-verus` issues
exactly `verus install --repo-root .` and then
`z3 install --repo-root . --install-dir .verus/z3`; and that `make verus`
issues exactly `verus run --repo-root . --proof-file verus/lapidary_proofs.rs`
with `VERUS_Z3_PATH` naming `.verus/z3/z3`.

`OB-KANI-COMPAT`, Kani compatibility guard.
`tests/kani_compatibility_contract.rs` parses `.cargo/config.toml` and every
workspace manifest through a pure evaluator that mirrors the positions
`prover-tools kani exec` accepts at the pinned commit. `codegen-backend` may
appear only as a boolean under `[unstable]` or as a string under
`[profile.<name>]`, with `<name>` matching `[A-Za-z0-9_-]+`. The evaluator
rejects package-scoped overrides, `include`, an `[env]` entry that routes the
compiler, and a `[build]` `rustc-wrapper`, `rustc-workspace-wrapper`, or
`rustdoc` entry in repository configuration. The test also asserts that the
`kani` recipe and `formal.yml` set no `CARGO_PROFILE_<NAME>_CODEGEN_BACKEND`,
which the tool refuses. Its failure message names `make kani` and constraint
C13. Non-vacuity: each rejected position is a seeded fixture that must fail,
and the repository's real LLVM configuration must pass. `make kani` remains the
behavioural check; this guard only gives early warning under `make test`.

## Plan of work

Each milestone follows Red-Green-Refactor: write the smallest failing test,
scenario, Kani harness, or Verus lemma statement; watch it fail for the
expected reason; make it pass minimally; refactor and rerun. Each milestone
ends with `make check-fmt`, `make lint`, and `make test` passing (run
sequentially through the `scrutineer` agent), plus `make kani` and `make verus`
where stated, and a commit.

### EP-M0a: workspace, prover tooling, guards, and spikes

Workspace. Convert `Cargo.toml` to a workspace whose root package stays
`cabochon` with `rust-version = "1.85"`. Move the `[lints.*]` tables unchanged
to `[workspace.lints.*]`, add the `kani` check-cfg entry, and declare
`[lints] workspace = true` in the root and every member. Create
`crates/cabochon-lapidary` and `crates/cabochon-substrate-testkit` with `//!`
documentation, `publish = false`, their own `rust-version`, and empty public
surfaces. The testkit is test support, consumed only from integration tests
under each crate's `tests/`, never from unit tests (a development-dependency
cycle would otherwise yield two copies of Lapidary's types). Add
`[workspace.dependencies]` entries with caret requirements in the commit that
first uses each; each dependency addition is its own commit. Run the `msrv`
job's command locally afterwards.

Prover tooling (decision T2). Add `tools/kani/VERSION` (`0.67.0`),
`tools/verus/VERSION` (the latest weekly release when EP-M0a starts),
`tools/verus/SHA256SUMS`, `tools/verus/README.md`, and
`tools/rust-prover-tools/REF` (`ref: <40-hex>`, the then-current commit of
`leynos/rust-prover-tools`, which must include `548a454`;
`f70b02f2b11d14c4141fd33aa5fa6407e1de858c` at approval). Add `.verus/` and
`.cache/` to `.gitignore` before the first install, so
`mdtablefix --git --include-untracked` never rewrites Verus's bundled Markdown
and the tool's verified archive caches stay untracked. Add the `install-kani`,
`install-verus`, and `verus` targets from `Interfaces and dependencies`; the
`kani` target arrives in EP-M0b, after S-KANI. None of these targets joins
`make all`, `make test`, or `make lint`, and none joins the build-standard
target lists, which read only `cargo` and `whitaker` commands. Until EP-M3,
`verus/lapidary_proofs.rs` holds S-VERUS's verified toy kernel, so `make verus`
always verifies a real file (`prover-tools verus run` has no skip mode). Add
the new targets to `.PHONY`.

Test infrastructure. Add `.config/nextest.toml` (a `render` test group for
later plans, and slow-test timeouts), one `rstest-bdd` smoke scenario in the
testkit, and one `#[gtest]` plus `#[rstest]` test proving the harnesses compose.

Guards first: `tests/substrate_dependency_contract.rs`,
`tests/lint_policy_contract.rs`, `tests/architecture_import_contract.rs`,
`tests/public_api_contract.rs`, `tests/prover_tooling_contract.rs`,
`tests/verus_mirror_contract.rs`, and the `OB-ARCH-FEATURES` extension, with
their shared rule tables in `tests/architecture/rules.rs` and their evaluator
fixtures. Each fails before the workspace and tooling exist. The import and
public-API guards run under `make test`, in a nextest test group with a
generous slow-test timeout, because they invoke Cargo and rustdoc.

Spikes, each recording hypothesis, command, and result in `Artefacts and notes`:

1. S-VERUS: a toy kernel with `i128` multiplication, an arithmetic shift,
   slices, and a `while` loop verifies under the pinned Verus through
   `make verus` (it becomes the EP-M0a content of `verus/lapidary_proofs.rs`);
   and, for decision D11, the same kernel written inside `verus!` with the
   matching crates.io `vstd` and `verus_builtin_macros` compiles and passes
   `make lint` and `make test`. Record the Rust toolchain the pinned Verus
   requires (`prover-tools verus run` installs it), whether
   `rust-toolchain.toml` interferes, and that Verus uses the Z3 at
   `VERUS_Z3_PATH`. The Kani half of this spike (building the single-source
   kernel under Kani's own `nightly-2025-11-21` toolchain, and finding the
   highest `rust-version` Lapidary can declare for it) runs at the end of
   EP-M0b.
2. S-KANI: after `make install-kani`, run

   ```bash
   prover-tools kani exec --installation "$HOME/.kani/kani-0.67.0" \
     --cwd crates/cabochon-lapidary --extra-arg=--package=cabochon-lapidary
   ```

   on one trivial harness with the repository's configuration unchanged.
   Hypothesis: it reports `VERIFICATION:- SUCCESSFUL`, as the 2026-11-04 probe
   did on a throwaway member. Record the exact outcome and whether the pinned
   tool still warns about `unstable.embed-metadata`. Confirm the pinned Kani
   route under the estate LLVM development configuration.
3. S-PUBAPI: `public-api` 0.52 accepts the rustdoc JSON that the pinned
   nightly emits for a small crate. If it does not, find the nightly that the
   release documents as supported, pin it in `tools/public-api/TOOLCHAIN`,
   install it through `make install-build-tools`, and have
   `tests/public_api_contract.rs` build rustdoc JSON with that toolchain;
   record the outcome in decision T14.

Documentation. Draft ADR 0009 (integer EMU geometry and fixed-point transforms)
as `docs/adrs/adr-0009-<title-slug>.md`, status `Proposed`. Record the
ownership, permitted callers, and reuse policy of Lapidary and the testkit in a
new crate-ownership subsection of `docs/cabochon-design.md` §8 and in
`docs/repository-layout.md`. Update `docs/developers-guide.md`: the "Lint
baseline" now describes `[workspace.lints]`; new sections cover the workspace,
the dependency rule and its contract test, test conventions and budgets, and
the prover tooling. Update `docs/contents.md`.

### EP-M0b: Kani route and `OB-KANI-COMPAT`

Use the pinned LLVM development configuration under C13. Write
`tests/kani_compatibility_contract.rs` (`OB-KANI-COMPAT`), add the `kani`
target and its `OB-PROVER-TOOLING` expectations, and run `make kani` on the
trivial harness, with `build-limits-status` showing its compiler invocations
admitted through the queue. Then run S-VERUS's Kani half and record the
outcomes. Cranelift is not required for the Rust build process, and no
Cranelift-specific contingency is part of this milestone.

### EP-M1: scene model and scene documents

Implement, each behind red tests: `units` (`Emu`, constructors, `parse`);
`geometry` (`Point`, `Size`, `Rect`, `Fixed16`, checked `Transform`, `Path` of
move, line, quadratic, cubic, and close segments, `FillRule`); `paint`
(`Colour` as sRGB with 16-bit channels and alpha, `Paint`, `Stroke` with width,
joins, caps, and a Fixed16 mitre limit); `text` (`TextRun`, `FontRequest`,
`TextDirection`, `LanguageTag`); `image` (`ImageResource` with PNG bytes,
declared pixel size, intrinsic size, and digest); `layer` (`LayerSpec` with
name, visible, and printable flags); `scene` (`Scene`, `Node`, `NodeId`,
`Group`, `Shape`, `TextNode`, `ImageNode`, `HitRegion`, `HitRegionId`,
`Subscene`, `OpaqueOrigin`, `Annotation`, `SemanticRole`, `PageGeometry`,
`OutputIntent`, `ColourIntent`, `PrintIntent`); `validate`; and `document`
(`SceneDocument` version 1, JSON through `serde_json`, image bytes in base64).
Domain types carry no `serde` derives; the private `document::wire` module
defines the data-transfer types that derive `Serialize` and `Deserialize`, and
`document` converts between them and the domain types, validating on the way in
(decision T15). Write the Kani harnesses for `OB-LAP-UNITS` and `OB-LAP-FIXED`
alongside. Put the scene generator in the testkit. Write a prose reference for
scene document version 1 for authors working in other languages (ADR 0004),
linked from `docs/contents.md`.

### EP-M2: resolution, device mapping, hit testing, damage, and accessibility nodes

Define the `TextLayout` port, `ShapedRun`, `ShapedGlyph`, `FontKey`,
`FontData`, and `FontSet`, and a deterministic `MonospaceTextLayout` fake in
the testkit (each grapheme advances by a fixed amount, with caret stops at
grapheme boundaries). Implement `resolve`, producing a `ResolvedScene` in scene
space: ordered `ResolvedItem`s (path, composed transform, effective clip as a
rectangle plus a sequence of polygons, conservative bounds, paint payload), the
group-span index, the used `FontSet`, and the hit list (curves flattened by
integer de Casteljau subdivision to a declared tolerance). Implement
`DeviceMapping` (`scene_to_device`, `device_to_scene`, `snap_out`,
`to_backend_units`), `PixelRect::dilated_by_one`, and `PageMapping`
(`to_page_units`), with the `OB-LAP-BACKEND` harnesses. Implement `hit_test`,
`hit_test_all`, `damage`, and `accessibility_nodes`, with the five kernels in
`crates/cabochon-lapidary/src/kernel/` as total, integer-only Rust shaped for
proof (slices, `while` loops, no preconditions). Write the property suites and
named cases for `OB-LAP-WINDING`, `OB-LAP-HIT`, `OB-LAP-DAMAGE`,
`OB-LAP-RESOLVE`, and `OB-LAP-A11Y`, and `contract.feature`.

### EP-M3: Verus proofs and formal CI workflow

Following S-VERUS's outcome, write the lemma statements first and run
`make verus` to see the expected open goals; then prove `OB-LAP-XFORM-BOUNDS`,
`OB-LAP-WINDING`, `OB-LAP-HIT`, `OB-LAP-DAMAGE`, and `OB-LAP-SNAP`, with
rectangle algebra as supporting lemmas. Proof files live under `verus/`
(`lapidary_proofs.rs` includes `lapidary_rect.rs`, `lapidary_transform.rs`,
`lapidary_winding.rs`, `lapidary_hit.rs`, `lapidary_damage.rs`, and
`lapidary_snap.rs`) or, on the single-source route, inside the kernel modules
with `verus/lapidary_proofs.rs` as the entry point. Enable `OB-PROOF-MIRROR`'s
minimum-region assertion. Add `.github/workflows/formal.yml`, triggered by
`workflow_dispatch` and a weekly schedule, that sets up Rust through
`setup-rust` with `install-mold: 'true'` (build scripts and procedural macros
still link through `scripts/clang-pinned-mold.sh`) and runs `make install-kani`,
`make kani`, `make install-verus`, and `make verus`; it must satisfy the
existing workflow contract tests. Leave ADR 0009 proposed for the 1.0.4 plan
(decision T16). Record the proof inventory, and what each proof does not cover,
in `docs/developers-guide.md`.

## Milestones and plateaus

Every milestone's conformance check asks whether its requirements are met, the
design is still followed, upstream assumptions hold, no unapproved interface,
dependency, trust boundary, or persisted format appeared, and trace links are
current. Recovery is to revert the milestone's commits (dependency additions
are separate commits). The compatibility decision is "none": every interface is
pre-1.0 and internal.

- EP-M0a. Outcome: a workspace with two member crates, Verus tooling,
  `install-kani`, Z3, guards, and the S-VERUS and S-KANI results. Evidence: all
  gates pass; the `msrv` command passes locally; `make verus` verifies
  S-VERUS's toy kernel; the five architecture guards pass and reject their
  seeded violations; S-PUBAPI's outcome is recorded; `cargo tree -p cabochon`
  is unchanged.
- EP-M0b. Outcome: Kani runs through `prover-tools kani exec` with the pinned
  LLVM development configuration. Evidence: `make kani` runs the trivial
  harness under compile admission; `OB-KANI-COMPAT` passes and rejects its
  seeded positions; the build-standard contracts pass; all gates pass.
  Recovery: revert the milestone's commits, which removes the `kani` target.
- EP-M1. Outcome: Lapidary models, validates, and round-trips scenes.
  Requirements: `RM-1.0.3` (data model), `TDD-VDI-RT`. Evidence: `OB-LAP-UNITS`,
  `OB-LAP-FIXED`, `OB-LAP-VALID`, and `OB-LAP-ROUNDTRIP` pass under
  `make test` and `make kani`.
- EP-M2. Outcome: Lapidary resolves, maps, hit-tests, damages, and extracts
  accessibility nodes. Requirements: `RM-1.0.3` (hit regions, invalidation,
  physical units), `TDD-LAP`, `TDD-PRES`. Evidence: `OB-LAP-BACKEND` (Kani),
  `OB-LAP-WINDING`, `OB-LAP-HIT`, `OB-LAP-DAMAGE`, `OB-LAP-RESOLVE`, and
  `OB-LAP-A11Y` property suites, and `contract.feature`.
- EP-M3. Outcome: the five kernels are proved. Evidence:
  `make verus` (whose recipe passes no extra Verus arguments) reports zero
  errors, and the verified-item count recorded at completion becomes the
  minimum; `OB-PROOF-MIRROR` finds five or more regions; `make kani` and
  `make test` pass. ADR 0009 is accepted by the 1.0.4 plan (decision T16).

## Behavioural specification

`crates/cabochon-substrate-testkit/tests/features/contract.feature`, bound with
`rstest-bdd` and run red first:

```gherkin
Feature: Lapidary scenes describe geometry independently of devices

  Scenario: The topmost hit region wins
    Given a scene with two overlapping hit regions "back" and "front"
    When the point inside both regions is hit-tested
    Then the result is "front"

  Scenario: Clipping hides hit regions
    Given a hit region inside a group clipped to its left half
    When a point in the right half of the region is hit-tested
    Then no hit region is reported

  Scenario: Embedded scenes keep their identity
    Given a scene that embeds another scene containing hit region "price"
    When a point inside "price" is hit-tested
    Then the result path names the embedded scene and then "price"

  Scenario: Editing one shape damages only that shape
    Given a resolved scene with three separated rectangles
    When the middle rectangle is recoloured
    Then the damage equals the middle rectangle's bounds

  Scenario: Scene documents round-trip
    Given a scene with a clipped, rotated group containing text and an image
    When it is encoded as a scene document and decoded
    Then the decoded scene equals the original
```

## Concrete steps

Run from the worktree root. Gates, sequentially, through `tee`:

```bash
set -euo pipefail

BRANCH=$(git branch --show-current | tr '/' '-')
make check-fmt 2>&1 | tee /tmp/check-fmt-cabochon-${BRANCH}.out
make lint 2>&1 | tee /tmp/lint-cabochon-${BRANCH}.out
make test 2>&1 | tee /tmp/test-cabochon-${BRANCH}.out
```

Formal gates:

```bash
set -euo pipefail

BRANCH=$(git branch --show-current | tr '/' '-')
make install-kani
make kani 2>&1 | tee /tmp/kani-cabochon-${BRANCH}.out
make install-verus
make verus VERUS_PROOF_FILE=verus/lapidary_proofs.rs 2>&1 | tee /tmp/verus-cabochon-${BRANCH}.out
```

MSRV check, from outside the checkout:

```bash
(cd /tmp && cargo +1.85.0 check --lib --all-features --locked \
  --manifest-path "$OLDPWD/Cargo.toml")
```

Expected Verus result after EP-M3:

```plaintext
verification results:: <N> verified, 0 errors
```

Focused loops:

```bash
cargo nextest run -p cabochon-substrate-testkit --test generated hits::
cargo nextest run -p cabochon-substrate-testkit --test generated damage::
```

## Validation and acceptance

- Tests: `make test` passes, including every obligation's tests and
  `contract.feature`.
- Verification: `make kani` discharges the constructors of `OB-LAP-UNITS` and
  `OB-LAP-FIXED`; `make verus` discharges the parser of `OB-LAP-UNITS`,
  `OB-LAP-BACKEND`, `OB-LAP-XFORM-BOUNDS`, `OB-LAP-WINDING`, `OB-LAP-HIT`,
  `OB-LAP-DAMAGE`, and `OB-LAP-SNAP` with no construct banned by C8 and no
  extra Verus arguments; the proof-hygiene and tooling contracts pass.
- Lint and formatting: `make check-fmt` and `make lint` pass with no
  `#[expect]` in Lapidary except where a reason cites a proven macro-expansion
  artefact (for example from `verus!`, if the single-source route is taken).
- Documentation: `make markdownlint`, `make nixie`, and `make spelling` pass.
- Architecture: `OB-ARCH-DEPS`, `OB-ARCH-FEATURES`, `OB-ARCH-LINTS`,
  `OB-ARCH-IMPORTS`, and `OB-ARCH-PUBAPI` pass, and each rejects its seeded
  violations.
- Compatibility: the `msrv` command passes.
- Kani route: `make kani` runs through `prover-tools kani exec` under the
  pinned LLVM development configuration, and `OB-KANI-COMPAT` passes.

Record red, green, and refactor evidence per milestone in `Artefacts and notes`.

## Idempotence and recovery

Every step is additive and rerunnable. The workspace conversion is one commit
and reverts cleanly; each dependency addition is its own commit.
`make install-kani` and `make install-verus` (including its Z3 step) are
idempotent: the prover tool verifies versions and checksums and reuses existing
installations (`.verus/` and `.cache/` are ignored by Git). If a gate fails,
fix the cause and rerun the whole sequence. Accept `insta` snapshot changes
only after confirming they reflect an intended contract change.

## Artefacts and notes

On 2026-12-12 the root MSRV check passed from outside the checkout. The
development configuration already selected LLVM. Kani 0.67.0 warned about the
unused `unstable.embed-metadata` key and ran on the unchanged configuration. A
scratch copy with unchecked inch multiplication failed with an overflow at
`Emu::from_inches`. The checked constructors passed `make kani` in 1.52 seconds
of verification with three cover properties. CaDiCaL and Kissat exceeded the
local trial budgets. The harness uses Z3 4.16.0 and compares against the
whole-unit bound before computing an exact product. A separate wider-product
experiment exceeded 90 seconds. Named tests retain the independent 128-bit
oracle. The parser proof remains open.

The standalone signed scaling probe passed `make verus` with five verified
checks and zero errors under Verus 0.2026.12.06.d8ac11a, Rust 1.100.1 and the
explicitly selected Z3. This establishes the probe only. The single-source
trial, production kernels and architecture checks remain in progress.

The geometry increment verified the production scaling harness in 13.23 seconds
and the constructor harness in 4.79 seconds. CaDiCaL exceeded the 90-second
fixed-point trial and default Z3 exceeded 120 seconds. Replaying the same
solver input with `smt.bv.solver=2` produced an unsatisfiable result. The
Kani-only launcher now uses this strategy. Neither the bounds nor the
arithmetic premises changed. Replacing the shift with truncating division
failed two unit cases. The symbolic mutation run timed out after 90 seconds.
Kani rejected the concrete witness of a coefficient of 32,768 and a length of
minus one EMU with the diagnostic `rounded above product`.

Verus verified eight checks including the mathematical enclosure lemma. The
lemma proves the step from floored bounds at all four corners to containment of
every exact image. It still needs the production refinement link. Generated
tests compare both output axes with exhaustive enumeration of the points of
small rectangles. The local coverage run measured 131 of 131 executable lines
with cargo-llvm-cov 0.9.0.

On 2026-12-24 `make verus` reported 171 verified and zero errors on the
production kernels. That count is the minimum from now on. `make kani` verified
eight harnesses and satisfied all 28 cover properties, with a separate witness
for each constructor. Verus rejected 17 faults, each seeded alone in a copy of
the kernels: two transform corners instead of four, a non-strict half-plane, an
inclusive scanline end, a dropped clip check, a wrong scan index, omitted
removed items, overlapping damage ends, snapping without a ceiling, a 2^25
renderer bound, an ignored decimal remainder, a dropped sign, a widened
coordinate limit, edges rounded to nearest, a needless extra pixel, an omitted
margin, a remainder reported before an excessive whole part, and a contract
that allows either fault.

The generated suites rejected ten further faults, each seeded alone in the code
outside the kernels: a print exclusion lost on groups, a missing placement
clip, an unclipped embedded page, an unclipped hit region, flattened accessible
children, an ignored mitre limit, clip corners rounded down or inward,
unreported new paint, and an ink extent one unit too narrow. No generated case
disagreed with the reference on the unmodified code.

## Interfaces and dependencies

### Workspace and Makefile

```toml
[workspace]
members = ["crates/*"]
resolver = "3"

[workspace.package]
edition = "2024"
license = "ISC"
repository = "https://github.com/leynos/cabochon"

[workspace.lints.rust]
# the existing [lints.rust] entries, unchanged, plus:
unexpected_cfgs = { level = "warn", check-cfg = ['cfg(kani)'] }

[lints]
workspace = true
```

```makefile
override PROVER_TOOLS_REF_FILE := tools/rust-prover-tools/REF
override PROVER_TOOLS_REF := $(shell awk '/^ref:/ { print $$2 }' $(PROVER_TOOLS_REF_FILE))
ifeq ($(shell printf '%s' '$(PROVER_TOOLS_REF)' | grep -Ec '^[0-9a-f]{40}$$'),0)
$(error PROVER_TOOLS_REF missing or malformed; expected "ref: <40-hex>" in $(PROVER_TOOLS_REF_FILE))
endif
override PROVER_TOOLS_SOURCE := git+https://github.com/leynos/rust-prover-tools.git@$(PROVER_TOOLS_REF)
PROVER_TOOLS_ORIGINS := $(origin PROVER_TOOLS_CONTRACT_TEST),$(origin PROVER_TOOLS)
ifeq ($(PROVER_TOOLS_ORIGINS),command line,command line)
else
override PROVER_TOOLS := $(UVX) --from "$(PROVER_TOOLS_SOURCE)" prover-tools
endif
KANI_VERSION := $(shell cat tools/kani/VERSION)
KANI_INSTALLATION ?= $(HOME)/.kani/kani-$(KANI_VERSION)
VERUS_PROOF_FILE ?= verus/lapidary_proofs.rs

install-kani: ## Install the pinned Kani release
	$(PROVER_TOOLS) kani install --repo-root .

kani: ## Run the Kani harnesses for the Lapidary kernels (added in EP-M0b)
	$(PROVER_TOOLS) kani check-version --repo-root .
	$(PROVER_TOOLS) kani exec --installation "$(KANI_INSTALLATION)" --cwd crates/cabochon-lapidary \
		--extra-arg=--package=cabochon-lapidary

install-verus: ## Install the pinned Verus release and its Z3 solver
	$(PROVER_TOOLS) verus install --repo-root .
	$(PROVER_TOOLS) z3 install --repo-root . --install-dir .verus/z3

verus: ## Run the Verus proofs
	VERUS_Z3_PATH="$(CURDIR)/.verus/z3/z3" $(PROVER_TOOLS) verus run --repo-root . --proof-file "$(VERUS_PROOF_FILE)"
```

`PROVER_TOOLS` is locked to the pinned source unless both
`PROVER_TOOLS_CONTRACT_TEST` and `PROVER_TOOLS` are given on the `make` command
line, which is the seam the contract test uses; environment values never unlock
it. `KANI_INSTALLATION` names the directory `cargo kani setup` creates for the
pinned release. The prover tool runs in the same clean Git environment as other
Git-backed tools.

### Lapidary (`cabochon-lapidary`)

```rust,no_run
pub struct Emu(i64);
impl Emu {
    pub const LIMIT: i64 = 1 << 47;
    pub const fn from_points(points: i64) -> Result<Self, LengthOutOfRange>;
    pub const fn from_millimetres(mm: i64) -> Result<Self, LengthOutOfRange>;
    pub const fn from_inches(inches: i64) -> Result<Self, LengthOutOfRange>;
    pub const fn from_reference_pixels(px: i64) -> Result<Self, LengthOutOfRange>;
    pub const fn from_emu(emu: i64) -> Result<Self, LengthOutOfRange>;
    pub const fn to_emu(self) -> i64;
    pub fn parse(text: &str) -> Result<Self, LengthParseError>; // "10.5pt", "3mm", "1in", "12px", "7emu"
}

pub struct Fixed16(i32);
impl Fixed16 {
    pub const ONE: Self = Self(65_536);
    // Every i32 is a valid 16.16 value, so unlike Emu this needs no range check.
    pub const fn from_bits(bits: i32) -> Self;
    pub const fn to_bits(self) -> i32;
}
pub struct Transform { pub xx: Fixed16, pub xy: Fixed16, pub yx: Fixed16, pub yy: Fixed16, pub tx: Emu, pub ty: Emu }

pub struct Scene {
    pub page: PageGeometry,
    pub output_intent: OutputIntent,
    pub colour_intent: ColourIntent,
    pub layers: Vec<LayerSpec>,
    pub root: Group,
    pub images: ImageStore,
}

pub enum Node {
    Group(Group),
    Shape(Shape),
    Text(TextNode),
    Image(ImageNode),
    HitRegion(HitRegion),
    Subscene(Subscene), // origin: OpaqueOrigin, transform, clip, scene: Arc<Scene>
}

pub enum OutputIntent { Screen, Document, Print(PrintIntent) }

pub trait TextLayout {
    fn layout(&self, run: &TextRun) -> Result<ShapedRun, TextLayoutError>;
    fn font_data(&self, key: FontKey) -> Option<FontData>;
}

// Each glyph names its font: fallback and mixed-direction text can mix fonts in one run.
pub struct ShapedGlyph {
    pub font: FontKey,
    pub glyph_id: u32,
    pub cluster: u32, // byte offset of the source cluster in the run's text
    pub origin: Point,
}

pub struct ShapedRun {
    pub glyphs: Vec<ShapedGlyph>,
    pub ink_bounds: Rect,
    pub caret_stops: Vec<CaretStop>,
}

pub fn resolve(scene: &Scene, layout: &dyn TextLayout) -> Result<ResolvedScene, ResolveError>;

pub struct DeviceMapping { pub origin: Point, pub scale: Scale120 }
impl DeviceMapping {
    pub fn scene_to_device(&self, point: Point) -> DevicePoint;
    pub fn device_to_scene(self, point: DevicePoint) -> Result<Point, GeometryOutOfRange>;
    pub fn snap_out(&self, rect: Rect) -> PixelRect; // no margin; see dilated_by_one
    pub fn to_backend_units(&self, point: Point) -> Result<BackendPoint, GeometryOutOfRange>; // 1/256 px, |v| < 2^24
}

pub struct PixelRect { pub left: i64, pub top: i64, pub right: i64, pub bottom: i64 }
impl PixelRect {
    // i64 edges: Emu::LIMIT leaves headroom, so adding a pixel cannot overflow.
    pub const fn dilated_by_one(self) -> Self;
}

pub struct PageMapping { pub origin: Point }
impl PageMapping {
    pub fn to_page_units(&self, point: Point) -> Result<BackendPoint, GeometryOutOfRange>; // 1/256 pt, |v| < 2^24
}

impl ResolvedScene {
    pub fn hit_test(&self, point: Point) -> Option<HitPath>;
    pub fn hit_test_all(&self, point: Point) -> Vec<HitPath>;
    pub fn accessibility_nodes(&self) -> AccessibilityNodes;
    pub fn fonts(&self) -> &FontSet;
}

pub fn damage(old: &ResolvedScene, new: &ResolvedScene) -> Damage;

impl SceneDocument {
    pub fn encode(scene: &Scene) -> Result<String, SceneEncodeError>;
    pub fn decode(text: &str) -> Result<Scene, SceneDecodeError>;
}
```

`ResolveError` covers `GeometryOutOfRange`, `TextLayout(TextLayoutError)`
(including `NoFontCovers`, which the 1.0.4 plan's text adapter raises), and
`Invalid(ValidationError)`.

### Dependencies

Caret requirements in `[workspace.dependencies]`; `Cargo.lock` records exact
versions. Use the newest compatible release when each milestone starts and
record deviations in `Decision log`.

- Lapidary: `serde` 1, `serde_json` 1, `base64` 0.22, `thiserror` 2. On the
  single-source route, `vstd` and `verus_builtin_macros` at the dated release
  matching `tools/verus/VERSION` (pre-release versions, so the requirement is
  exact; the documented exception to caret requirements).
- Architecture guards (root package development dependencies): `syn` 3
  (features `full` and `visit`), `cargo_metadata` (newest release),
  `public-api` 0.52, and `rustdoc-json` 0.9, alongside the existing `toml`,
  `cap-std`, and `camino`.
- Development: `rstest` 0.26, `rstest-bdd` 0.6, `rstest-bdd-macros` 0.6,
  `googletest` 0.14, `pretty_assertions` 1.4, `insta` 1.49, `proptest` 1.11, and
  `proc-macro2` 1 (spec-mirror fallback only).
- Tooling: Kani 0.67.0 (`tools/kani/VERSION`), Verus (`tools/verus/VERSION`),
  `rust-prover-tools` (`tools/rust-prover-tools/REF`), and Z3 4.16.0 (pinned by
  `rust-prover-tools`).

## Documentation obligations

- ADR 0009 (integer EMU geometry and fixed-point transforms) under
  `docs/adrs/`, named per the style guide and referenced from
  `docs/cabochon-design.md` §15.
- `docs/cabochon-design.md`: the crate-ownership subsection (EP-M0a) and, in
  §8.3, the Lapidary contract summary and proof inventory, with the
  proof-driven representation decisions stated as design facts: half-open
  integer rectangles, checked transforms, non-zero winding with half-open
  crossings, topmost-wins scanning, prefix and suffix damage over interned
  keys, and edge snapping.
- `docs/developers-guide.md`: the workspace, the dependency rule and its
  contract test, test conventions and budgets, the prover tooling, and the
  proof inventory with what each proof does not cover. Repository layout stays
  in `docs/repository-layout.md`.
- A prose reference for scene document version 1.
- `docs/developers-guide.md`: the architecture guards, their rule tables,
  how to add a row, their blind spots, and the `public-api` toolchain coupling.
- `docs/developers-guide.md`: the estate LLVM development standard and the
  pinned Kani route, including the configuration positions `OB-KANI-COMPAT`
  protects.
- `docs/repository-layout.md` and `docs/contents.md` list every new directory
  and document.

## Revision notes

- 2026-10-23: created by decomposing the reviewed step-level plan
  (`docs/execplans/1-0-establish-gem-substrate-contracts.md` at commit
  `616a8fa`) into four task-level plans. This plan carries the step plan's
  EP-M0 (workspace, tooling, guards), EP-M1, EP-M2a, and EP-M2b, and its
  Lapidary obligations. New here: Kani and Verus run through `rust-prover-tools`
  (`kani exec` replaces the hand-rolled recipe; decision T2), and backend-unit
  conversion moves from Burin into Lapidary so Kani checks a small crate
  (decision T3).
- 2026-10-23: applied the cross-plan consistency review.
  `prover-tools kani exec` refuses this repository's codegen-backend
  configuration at the pinned commit, so `make kani` runs `cargo kani` from the
  parent directory (as `lint-whitaker` does) and joins the held-out target
  list, with S-KANI re-checking `kani exec` (decision T2). The `FORMAL-SKIP`
  stub became S-VERUS's verified toy kernel, S-VERUS now checks that the
  single-source kernel builds under Kani's older toolchain, the testkit gained
  a dependency-contract rule, `formal.yml` installs `mold`, the 2^24
  backend-unit limit is a recorded risk, and decision T8 records one pull
  request per plan.
- 2026-10-23: following the reviewer's direction that Kani is more important
  than Cranelift, replaced the handwritten `cargo kani` route with
  `prover-tools kani exec` (constraint C13, decisions T2 and T10). EP-M0 is now
  EP-M0a (workspace, tooling, guards, spikes) and EP-M0b (the Kani route). If
  `kani exec` cannot run while Cranelift is configured, as at the pinned
  commit, EP-M0b expunges Cranelift, guards against its return
  (`OB-KANI-COMPAT`), records ADR 0013, and raises an issue to revisit the
  matter six months later. ADR 0013 is reserved for that decision (T9).
- 2026-10-23: raised
  `rust-prover-tools`
  [#206](https://github.com/leynos/rust-prover-tools/issues/206) asking
  `kani exec` to support a configured development codegen backend, and recorded
  the reviewer's acceptance of losing Cranelift until it is resolved. The
  planned Cabochon revisit issue now falls due when #206 is resolved or six
  months after removal, whichever comes first (decision T10).
- 2026-10-23: folded in the architecture-enforcement assessment of
  `leynos/wildside`, `leynos/corbusier`, `leynos/mxd`, and `leynos/statelet`
  pull request #137 (decisions T13 to T15). `OB-ARCH-DEPS` now uses allow-lists
  and counts build edges; new guards check lint inheritance and prove the lints
  fire (`OB-ARCH-LINTS`), confine external crates and float expectations by
  module with a `syn` import lint (`OB-ARCH-IMPORTS`), and reject third-party
  types in public APIs with the `public-api` crate (`OB-ARCH-PUBAPI`, spike
  S-PUBAPI). Every guard separates a tested pure evaluator from its input
  adapter and carries repair hints. Lapidary's domain types drop their `serde`
  derives in favour of private data-transfer types in `document::wire`.
- 2026-11-04:
  `rust-prover-tools`
  [#206](https://github.com/leynos/rust-prover-tools/issues/206) was resolved by
  `rust-prover-tools`
  [#217](https://github.com/leynos/rust-prover-tools/pull/217), and the
  reviewer approved this plan. Cranelift now stays (constraint C13, decision
  T10); expunging it is a contingency. `OB-KANI-COMPAT` no longer guards
  against Cranelift's return: it keeps the configuration within what
  `kani exec` accepts. Moved the pin to `f70b02f`. A probe against
  `origin/main` confirmed the route and found that `kani exec` requires an
  `--extra-arg`, so `make kani` passes a package selector. Added the Z3 install
  and `VERUS_Z3_PATH`, which the tool now separates from Verus, and ignored
  `.cache/`.
- 2026-11-05: applied review findings. `OB-LAP-SNAP` as written was false,
  because flooring and ceiling cannot contain a pixel one away from the
  rectangle. `snap_out` now adds no margin, the new `PixelRect::dilated_by_one`
  adds it, and the obligation proves both clauses. `Fixed16` gained the public
  constructor that `Transform`'s public fields require. Stopped the logged
  gates masking failures through `tee`.
- 2026-11-05: applied the second review round. `OB-LAP-HIT` now separates the
  proved index-returning kernel from the public `HitPath`-returning `hit_test`,
  and log paths are safe for branch names containing a slash.
- 2026-11-05: applied the third review round. `Emu` gained an exact `emu` format
  and checked `from_emu`, because `parse(format(e)) == e` could not hold for
  one EMU. `FontKey` moved from `ShapedRun` to the new `ShapedGlyph`, so
  fallback can mix fonts in one run. The MSRV command no longer moves the shell
  out of the checkout.
- 2026-12-12: began workspace implementation. Both installers provision Z3
  because the signed conversion harness requires it. The Kani recipe prepends
  the local solver directory to its own process path.
- 2026-12-12: recorded the signed transform implementation and solver
  experiment. The next work must connect production bounds to the theorem and
  continue the scene model.

- 2026-12-24: applied the maintainer's sequencing and scope decisions (T16 and
  T17) and removed the blocked status. Recorded the stronger proof methods, the
  clip policy, the solver and the comparison method (T18 to T21). Added the
  warm-up for builds that tests start (T22) and the fault order (T23).

[assessment]: https://github.com/leynos/cabochon/pull/134#issuecomment-7659937504
[assessment2]: https://github.com/leynos/cabochon/pull/134#issuecomment-8040119534
[proof]: https://github.com/leynos/cabochon/pull/134#issuecomment-7659864576
[proof2]: https://github.com/leynos/cabochon/pull/134#issuecomment-8040207687
