# Currency authoring contract version 1

The [shared fixture](../tests/fixtures/currency-v1.json) is the independent
example for [ADR 0004](adrs/adr-0004-require-interoperable-authoring-paths.md).
All candidates consume the same initial state and compare observed outputs with
the same expectations. The host supplies identities, grants, revisions and
transaction identifiers. A source declaration cannot mint them.

## Identity and values

Read each identity or revision as 16 bytes encoded by 32 lower-case hexadecimal
digits in byte order. The source belongs to `cabochon.currency`. Its base is
immutable. The amount is an integer count of minor units, with two decimal
places in this exercise. The fixture starts at GBP 12.50. An edit to GBP 15.00
changes the revision and preserves the source, base and opaque `extension`.
Reject a replacement with a different base. No conversion writes the source.

## Discovery and invocation

Compare all four fields of each selector declaration in name order.
`amount.read` takes no argument and returns the base and minor units.
`amount.replace` takes that pair and returns no value on success. Bind grants
to the authenticated subject, source and selector. Discovery alone returns
metadata. Attempting to invoke with only that metadata yields `missingGrant`. A
read-only grant for replacement yields `readOnly`. A write grant without a
transaction yields `missingTransaction`. Use an otherwise valid call for each
test. None of these attempts may enter the mutation handler.

A read needs no transaction. A replacement requires a fresh active transaction
and the expected source revision. Abort a prepared replacement and check the
`before` results. Repeat in a new transaction, commit once with the fixture's
edit revision and check the `after` results. A further replacement conditioned
on the initial revision yields `conflict` and leaves the committed view intact.
Run the [provider checks](developers-guide.md#checking-editable-providers) for
recovery and unknown fields.

## Presentations and insertion

Multiply the minor units by the presentation numerator and divide by its
positive denominator. Both examples give exact integral results. The rate is
fixed test data. No network or floating-point conversion is needed. Display the
code, a space and the amount with two decimal places.

In a document transaction, insert the designated placement pointing at
`embed.source` with the named presentation and current-head tracking. The
placement and document identities are distinct from the source. Check the euro
text before and after the source commit, then reopen and resolve that same
placement. It must still display EUR 18.00. A copied string cannot meet the
identity and update requirements.

## Scope

Version 1 fixes the comparison inputs and observable outcomes. It leaves
authoring syntax, storage encoding, localization and general exchange-rate
policy open. The fixture consistency tests run with
`cargo test -p cabochon-provider-testkit --test currency`. Each implementation
also needs to execute the contract through its own public operations.

## Reproducing the first three authoring routes

Start with the [comparison host](../crates/cabochon-runtime/tests/authoring.rs)
and an installed development toolchain. Each route has two steps to the first
text presentation. Supply one source file and run its case. For example:

```sh
cargo test -p cabochon-runtime --test authoring shared_contract::case_2_compact -- --nocapture
```

The output starts with `sterling = GBP 12.50` and `euro = EUR 15.00`. The
second pair shows the edit. The following counts include each non-blank source
line except full-line comments, with indentation and newline bytes. They
exclude the supplied host and the fixtures.

| Source under `crates/cabochon-runtime/tests/authoring/` | Case suffix        | Lines | Bytes | Additional concepts                                              |
| ------------------------------------------------------- | ------------------ | ----: | ----: | ---------------------------------------------------------------- |
| `direct.rs`                                             | `case_1_rust`      | 14    | 390   | Imports, function, struct construction and vector                |
| `currency.selectors`                                    | `case_2_compact`   | 5     | 109   | Ordered declarations                                             |
| `currency.objective`                                    | `case_3_objective` | 6     | 158   | Implementation block, typed method signatures and argument label |

Every author names the provider, base currency, read and write methods, and two
views with rational rates. The compact form infers the two method signatures.
Objective Rust spells them out. The Rust author can construct registrations
directly and call additional Rust libraries. The other two routes expose only
host operations. All three require broker authority.

The Rust example rejects duplicate bindings during registration with
`duplicate selector registration`. An incomplete compact header reports an
invalid declaration at byte 14. An incorrect Objective Rust return type reports
byte 27. These checks measure diagnostic location and coverage. They do not
measure how easily an unfamiliar author corrects a mistake.

The comparison runs in a test process with static source files. A document
transaction publishes the placement in Enfilade history. Reopening decodes the
stored reference and queries the current source again. The prototype measures
text presentation and in-memory interoperability. A rendered window, durable
storage and human usability require separate evidence.

## Reproducing the dynamic route

The [Rhai source](../crates/cabochon-runtime/tests/authoring/currency.rhai)
uses 14 lines and 461 bytes under the same counting rule. It adds functions,
function pointers, maps, trait composition and a runtime type check. The Rust
sample now explicitly selects native methods, adding one line to that sample.
Supply the script, then run:

```sh
cargo test -p cabochon-runtime --test authoring dynamic_contract -- --nocapture
```

The initial and edited amounts match the other three routes. The host requires
a query and edit function. An empty composition fails with
`missing method query`. The script receives integer amounts and currency codes.
The broker retains authority. A test changes the script results by one and two
minor units to detect a binding that bypasses either function.

The comparison accepts repository-owned scripts up to 4096 bytes. Each
evaluation has a 4096-operation limit, eight call levels, expression depth
limits of 32 at top level and 16 in functions, 256-byte strings and collections
of at most 16 elements. These limits bound the example. Running third-party
code would require a separate isolation decision.

## Persistent bindings

The [production tests](../crates/cabochon-currency/tests/provider.rs) use the
same fixture for the compact and direct providers. Each route opens a local
project, checks the provider contract, then reads the committed edit through
the other route. The
[output scenario](../crates/cabochon-currency/tests/output.rs) projects the
converted amount through all eight workstations.
