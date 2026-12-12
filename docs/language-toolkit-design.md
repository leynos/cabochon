# Language toolkit and provider distribution

Draft for language, runtime and packaging implementers. Covers
[roadmap](roadmap.md) steps 7.3 and 7.6–7.9. The
[Cabochon design](cabochon-design.md) and accepted ADRs govern the runtime. The
proposed [object protocol](object-protocol-design.md) defines observable
behaviour. No new syntax, dependency, binary format or compiler is selected by
this draft.

## 1. One amount across languages

A developer should be able to begin with a declaration, write a custom method,
and move expensive work into Rust without copying a document's objects.
[Étoilé LanguageKit](https://etoileos.com/etoile/features/languagekit/) used a
shared Objective-C object model and syntax trees that could be interpreted or
compiled. Cabochon's interoperability point is a typed message to a persistent
receiver. Languages can retain distinct object layouts, memory management and
syntax.

Keep the runtime usable without a compiler or editor. Only a provider that
needs an interpreter should require one. The developer toolkit owns source,
analysis, lowering and optional compilation. The runtime checks descriptors,
mediates effects and owns publication. The workbench owns author interaction.

| Path                    | Existing evidence                                                                | Next question                                                       |
| ----------------------- | -------------------------------------------------------------------------------- | ------------------------------------------------------------------- |
| Compact declarations    | The desk loads external declarations for two currency methods and rational views | Can the author reach the definition from a running control?         |
| Direct Rust             | Typed implementations and linked registrations                                   | Can generated bindings preserve all manual checks?                  |
| Rhai                    | A bounded test adapter composes query and edit functions                         | Can a new method run, fail and be replaced under the same protocol? |
| Objective Rust          | A comparison grammar describes signatures                                        | Does explicit typing help when implementing a real method?          |
| Dynamic object language | Proposed                                                                         | Which syntax and diagnostics help an author repair a method?        |

[ADR 0016](adrs/adr-0016-start-with-compact-currency-declarations.md) continues
to govern the first exercise. Keep new engines in experimental hosts until an
ADR accepts their support costs and containment model.

## 2. Bind a method without exposing the host

Start from the
[Rhai comparison](../crates/cabochon-runtime/tests/authoring/dynamic.rs).
Replace its fixed list of names with owned, validated descriptors in the
experimental host. Require a module to declare the protocols it implements,
method signatures, permitted imports, payload versions and optional source
locations. Validate every required method before registration. Duplicate
selectors, a missing method or a changed effect reject the entire candidate.

Use a synthetic author-owned example beyond the existing comparison. Define an
exact conversion function for a rational rate. Accept a numerator, positive
denominator and signed minor units. Use a checked wide intermediate. Reject
non-integral results and out-of-range outputs. Include the fixture rate of six
fifths and a second exact rate to expose a hard-coded answer. Read the amount
through the existing selector. Keep calculation separate from the authorized
replacement. A method that returns an invalid record cannot update the source.

For mixed implementations, route each selector to exactly one adapter within
the checked binding. A Rust read and an interpreted replacement may share a
receiver. Cross-language calls use the broker, even within a provider.
Translate only the declared values. Convert a guest exception, panic in a
contained worker or failed conversion into a bounded error. Never unwind across
an engine boundary.

### 2.1. A typed Rust path

First implement an explicit adapter. Generate registration, type conversion,
source metadata and documentation only after the currency and a second provider
expose repeated work. Use `inventory` for linked contributions. Validate
dynamically supplied descriptors separately at activation. A registration
describes a method and cannot convey a grant.

A Rust method receives typed arguments, a scoped context and a snapshot. It
returns a typed result or a candidate edit. The coordinator retains commit
authority. Reject borrowed data escaping the invocation, incompatible return
types and ambiguous registrations. Use compile-pass and compile-fail fixtures
for generated code and compare its behaviour with the manual adapter. Keep
direct Rust available for native integrations.

### 2.2. Limits and containment

The [Rhai limits](https://rhai.rs/book/safety/max-operations.html) provide one
guard against runaway evaluation. Start the currency experiment with the
existing adapter's 4096 operations and eight call levels. Keep its expression
and collection bounds. Charge host calls, queued work, captured data and nested
sends separately. A loop inside an imported function must not evade the
invocation deadline.

Run only trusted fixture code in the initial experiment. Before accepting
external code, require an isolated worker with explicit imports, no ambient
project handles, bounded memory, request and reply sizes, queue capacity,
execution time and cleanup. Set numeric limits in the host profile and refuse
activation if any required limit is absent. Cap retries and maintain one
monotonic deadline through cancellation and worker disposal. Disable the route
if cleanup cannot complete. Reject guest requests for undeclared host
facilities. A process boundary alone does not establish isolation.

### 2.3. Experimental host profile

Use a single outstanding call per experimental worker with no waiting queue.
For the currency trial, start with 64 mebibytes of worker memory, the protocol
message limits and a two-second end-to-end deadline. Reserve the last 250
milliseconds for cancellation and cleanup. Reject further work while the worker
is busy. Nested sends consume the same budget. Never retry a timed-out mutation
automatically. These are proposed fixture limits. Measure them before selecting
production defaults.

## 3. Compare executable language frontends

Use one task for both syntax trials. Define a method on an amount, invoke the
existing read selector and pass the returned value to a local exact conversion
function. The following sketches express the same method. Neither is accepted
source syntax.

```text
euroMinor
    | amount |
    amount := self amountRead.
    ^ self convert: amount minor numerator: 6 denominator: 5
```

```text
method euroMinor() {
    let amount = self.amountRead()
    return self.convert(amount.minor, 6, 5)
}
```

The frontend resolves `amountRead` to the declared `amount.read` selector. Bind
the local conversion function explicitly. Reject ambiguous aliases. An
asynchronous read must be awaited explicitly in both dialects. Source errors
identify the unresolved send or argument and its expected contract.

Start with lexical bindings, messages, immutable values, blocks with lexical
capture and explicit returns. Compose reusable behaviour through traits.
Require an explicit choice or alias for conflicting methods. Traits cannot
introduce hidden state or widen a protocol. Infer optional local types. Check
exported types and effects at the protocol boundary on every path.

Add exhaustive matching on tagged results, explicit asynchronous sends and
cancellation in separate examples. An unmatched variant yields a diagnostic. A
suspended block cannot retain a mutable borrow or revive an expired grant. Keep
non-local returns, unrestricted reflection, implicit delegation and native
pointer access outside the first language.

Use Logos and Chumsky for owned grammars. Preserve the source digest and UTF-8
byte ranges through parsing and lowering. Keep comments and whitespace for
source edits. Evaluate a lossless tree or incremental database only if editing
measurements justify it. Compare method completion, error repair, navigation
and Rust handover. Choose one syntax, revise the experiment or retain only the
existing paths. Two spellings of a method do not establish independent language
support.

## 4. Extract the common toolkit

Require two independently executable frontends before extracting shared
compiler abstractions. The embedded engine may use its own syntax tree. Share
only behaviour demonstrated by both. A language may implement the object
protocol directly without adopting Cabochon's compiler pipeline.

| Stage   | Input and output                                           | Rejection boundary                                                       |
| ------- | ---------------------------------------------------------- | ------------------------------------------------------------------------ |
| Parse   | Versioned source to language-specific syntax and spans     | Invalid text, excessive nesting or incomplete input                      |
| Resolve | Syntax to scoped names, trait choices and imports          | Ambiguity or undeclared dependency                                       |
| Lower   | Resolved methods to typed control flow and a source map    | Unsupported operation or missing span                                    |
| Verify  | Intermediate representation (IR) to an executable unit     | Invalid branch, use before definition, illegal effect or invalid capture |
| Execute | Verified unit and host context to a value or proposed edit | Denial, exhaustion, conflict or cancellation                             |

Represent constants, records, branches, local calls, closures, message sends,
matches, suspension, return and failure explicitly. A send names a protocol and
selector and consumes a receiver and typed arguments. The host supplies
authority at execution. The IR cannot encode a grant or a direct pointer to a
provider. Mark effectful operations and suspension points. Optimizers must
preserve send order, grant checks, cancellation points and source mappings.

For the converter, the lowered path loads the receiver, sends `amount.read`,
checks the currency tag, extracts minor units and executes the checked
conversion. An inlined getter that bypasses the broker is invalid even when it
returns the expected amount. A debugger must still associate the send with its
original expression.

Use a small independent language, such as a restricted formula frontend, to
test reuse without changing the production formula grammar. Require the same
externally visible calls, diagnostics and effects with no new runtime dispatch
branch. Keep the toolkit internal until that experiment demonstrates which APIs
can remain stable.

## 5. Earn compiled execution

Interpret verified units first. Record cold start, time from edit to first
result, warm execution, peak memory and the cost of crossing into a host
method. Separate compilation, queueing and cache hits. Run both single currency
conversions and a representative batch with identical inputs. Set the
performance target before choosing a backend. Keep the interpreter if no
measured bottleneck justifies compilation.

Compare a portable WebAssembly component with a trusted native backend such as
Cranelift or LLVM.
[WebAssembly Interface Types](https://component-model.bytecodealliance.org/design/wit.html)
offer a candidate vocabulary for records, variants and resources.
[Wasmtime interruption](https://docs.wasmtime.dev/examples-interrupting-wasm.html)
offers a way to bound guest execution. Neither choice defines Cabochon
authority, host-call costs or storage. Keep native compilation of untrusted
code out of scope. A backend experiment changes no repository build defaults.

A background compiler reads an immutable source snapshot. Key cached code by
source and dependency digests, protocol and IR versions, compiler build,
target, enabled features and policy profile. Bound the queue and cache,
coalesce superseded edits and cancel obsolete jobs. Write a temporary file and
publish it atomically only after verification. Discard a late result if its key
no longer matches. A missing or corrupt cache can fall back to interpretation
only under the same policy and before execution begins. Never repeat an
effectful invocation because compilation failed.

## 6. Distribute a provider independently

A proposed bundle contains a manifest, protocol versions, module entry points,
dependencies and their digests, supported schemas, required imports, runtime
compatibility, tests and optional source maps. Keep private source optional.
Native Rust layout is local to one build. Select a versioned message or
component interface before independent binary distribution. Do not load
arbitrary shared libraries from a project.

1. Inspect bounded metadata without executing code. Check provenance,
   integrity, compatibility and dependency cycles. Present the publisher,
   requested access and affected projects before installation.
2. Stage immutable artefacts and check examples in isolation. Installation
   adds availability only. Require separate activation and fresh grants.
3. Upgrade through
   [live replacement](object-protocol-design.md#4-replace-behaviour-safely).
   Pin the last compatible artefact for rollback. Reject partial updates.
4. On removal, close admission, revoke grants, retire workers and invalidate
   caches. Preserve user data and opaque links. Reinstallation requires new
   approval. If a running project still depends on the provider, explain the
   consequences and offer cancellation.

The first release gate requires a documented trust root, update and revocation
policy, resource limits and worker isolation on the phase 5 host. Defer a
public catalogue, remote execution and enterprise policy.

## 7. Verification and release decisions

Run [the shared fixture](currency-contract-v1.md) across manual Rust, generated
Rust, compact, interpreted and any compiled bindings that claim its protocol.
Compare normalized values, denial categories, receipts, stored unknown fields
and ordered host calls. Mutate a method and remove one authority check in
separate negative controls. Generated inputs cover malformed source, nested
values and instruction sequences. A syntactically valid module can still
violate an effect rule.

Use an independent mathematical model for exact conversion and bounded checks
for signed overflow and division. Prove a lowering rewrite only when the
rewrite is selected. Its premise must include effects and possible failure.
Conformance examples alone cannot establish compiler equivalence.

Cross language, backend, architecture and cache state pairwise. Exercise every
combination of upgrade, revocation and an in-flight mutation, plus worker
death, lost reply and restart. Record the supported combinations, explicit
exclusions, measured costs and recovery evidence before promoting a backend or
distribution format.
