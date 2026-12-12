# 🛡️ Reliable testing in Rust via dependency injection

Writing robust, reliable, and parallelizable tests requires an intentional
approach to handling external dependencies such as environment variables, the
filesystem, or the system clock. Functions that directly call `std::env::var` or
`SystemTime::now()` are difficult to test because they depend on global,
non-deterministic state.

This leads to several problems:

- **Flaky Tests:** A test might pass or fail depending on the environment it
  runs in.
- **Parallel Execution Conflicts:** Tests that modify the same global
  environment variable (`std::env::set_var`) will interfere with each other
  when run with `cargo test`.
- **State Corruption:** A test that panics can fail to clean up its changes to
  the environment, poisoning subsequent tests.

The solution is a classic software design pattern: **Dependency Injection
(DI)**. Instead of a function reaching out to the global state, its
dependencies are provided as arguments. The
[mockable](https://docs.rs/mockable/latest/mockable/) crate offers a convenient
set of traits (`Env`, `Clock`, etc.) to implement this pattern for common
system interactions in Rust.

______________________________________________________________________

## ✨ Mocking environment variables

### 1. Add `mockable`

Use the production trait in the application and enable the mock generator only
for development builds.

```toml
[dependencies]
mockable = "3.0.0"

[dev-dependencies]
mockable = { version = "3.0.0", features = ["mock"] }
```

### 2. Read through the environment port

The host composition root passes `&mockable::DefaultEnv`. Keep language
selection in a function accepting `&impl Env`. For example, ignore an empty
message language when selecting a fallback.

```rust
use mockable::Env;

fn message_language(env: &impl Env) -> Option<String> {
    env.string("LC_MESSAGES").filter(|tag| !tag.is_empty())
}
```

The `string` method treats missing and non-Unicode values as absent. A caller
needing to distinguish those cases must use a different input contract.

### 3. Exercise the same function with injected data

```rust
#[cfg(test)]
mod tests {
    //! Isolate a language preference from the ambient desktop.

    use super::message_language;
    use mockable::MockEnv;

    #[rstest::rstest]
    fn preferred_language() {
        let mut env = MockEnv::new();
        env.expect_string().returning(|key| {
            (key == "LC_MESSAGES").then(|| "fr_CA".to_owned())
        });
        assert_eq!(
            message_language(&env).as_deref(),
            Some("fr_CA"),
            "lost the message language"
        );
    }
}
```

Run `cargo test -p cabochon-hello-window --bin cabochon-hello-window` for the
full preference order, including empty and encoded values. Environment changes
in end-to-end tests belong on the child process only.

## Measuring elapsed time

Use `monotony::MonotonicClock` for deadlines. Supply `StdMonotonicClock` in
production and a shared manual clock with the `test-util` feature in tests.
Advance the clock explicitly through the expiry boundary. The broker's
[expiry scenarios](../crates/cabochon-runtime/tests/expiry.rs) pass a clone of
the same manual clock to the broker and the scenario driver, so tests need no
sleep or process-global state. Run
`cargo test -p cabochon-runtime --test expiry` to check that a grant expires at
its deadline.
