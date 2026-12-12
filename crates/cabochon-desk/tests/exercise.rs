//! Independent process for each command, including provider reactivation.
use std::process::{Command, Output};

use pretty_assertions::assert_eq;
use rstest::{fixture, rstest};
use rstest_bdd_macros::{given, scenario, then, when};
use serde_json::{Value, json};
use tempfile::TempDir;

type Failure = Box<dyn std::error::Error>;
const DESK: &str = env!("CARGO_BIN_EXE_cabochon-desk");

/// A project survives across short-lived host and provider instances.
struct Exercise(TempDir);

#[fixture]
fn exercise() -> Result<Exercise, Failure> {
    let project = tempfile::tempdir()?;
    Ok(Exercise(project))
}

impl Exercise {
    /// Start a fresh host. Hosted runs get their own private compositor.
    fn invoke(&self, args: &[&str]) -> Result<Output, Failure> {
        let mut cmd = if args.contains(&"--hosted") {
            let mut wrapper = Command::new("bash");
            wrapper.arg("../../scripts/test-hosted.sh").arg(DESK);
            wrapper
        } else {
            Command::new(DESK)
        };
        Ok(cmd
            .arg("--project")
            .arg(self.0.path())
            .args(args)
            .output()?)
    }

    fn bytes(&self, args: &[&str]) -> Result<Vec<u8>, Failure> {
        let output = self.invoke(args)?;
        if !output.status.success() {
            return Err(String::from_utf8(output.stderr)?.into());
        }
        Ok(output.stdout)
    }

    fn run(&self, args: &[&str]) -> Result<Value, Failure> {
        Ok(serde_json::from_slice(&self.bytes(args)?)?)
    }

    fn refused(&self, args: &[&str], reason: &str) -> Result<(), Failure> {
        let result = self.invoke(args)?;
        let stderr = String::from_utf8(result.stderr)?;
        let message = stderr
            .lines()
            .find(|line| line.starts_with("cabochon-desk: "))
            .ok_or("missing host diagnostic")?;
        assert_eq!(result.status.success(), false, "accepted {args:?}");
        assert_eq!(result.stdout.len(), 0, "unexpected output");
        assert_eq!(
            message.contains(reason) && message.len() < 256,
            true,
            "{message}"
        );
        Ok(())
    }
}

#[fixture]
fn case_dir() -> std::cell::OnceCell<Exercise> {
    // Keep the temporary directory alive for all three steps.
    std::cell::OnceCell::new()
}

#[given("a document displaying a compact currency object")]
fn insert(case_dir: &std::cell::OnceCell<Exercise>) -> Result<(), Failure> {
    case_dir.set(exercise()?).map_err(|_| "duplicate project")?;
    let desk = case_dir.get().ok_or("missing project")?;
    desk.run(&["create"])?;
    let before = desk.run(&["insert"])?;
    insta::assert_snapshot!(serde_json::to_string(&before)?,@r#"{"access":"read, write","amount":"EUR 15.00","document":"04040404040404040404040404040404","placement":"05050505050505050505050505050505","provider":"cabochon.currency","revision":"02020202020202020202020202020202","selectors":{"read":"amount.read Read Unit -> Currency","write":"amount.replace Write Currency -> Unit"},"source":"01010101010101010101010101010101","view":"euro","views":["euro","sterling"]}"#);
    Ok(())
}

#[when("the Rust provider saves a new balance")]
fn save(case_dir: &std::cell::OnceCell<Exercise>) -> Result<(), Failure> {
    case_dir.get().ok_or("missing project")?.run(&[
        "--binding",
        "rust",
        "save",
        "--minor",
        "1500",
    ])?;
    Ok(())
}

#[then("the compact provider reopens the same placement with the new balance")]
fn reopen(case_dir: &std::cell::OnceCell<Exercise>) -> Result<(), Failure> {
    let desk = case_dir.get().ok_or("missing project")?;
    let state = desk.run(&["inspect"])?;
    assert_eq!(
        state.get("amount"),
        Some(&json!("EUR 18.00")),
        "live balance"
    );
    assert_eq!(state.get("source"), Some(&json!("01".repeat(16))), "source");
    assert_eq!(
        state.get("placement"),
        Some(&json!("05".repeat(16))),
        "placement"
    );
    let tree = desk.run(&["inspect", "--emit", "accessibility"])?;
    let hits = desk.run(&["inspect", "--emit", "hits"])?;
    for output in [&tree, &hits] {
        assert_eq!(
            output.pointer("/contents/0/path/origins/0"),
            Some(&json!(vec![5; 16])),
            "origin"
        );
    }
    assert_eq!(
        tree.pointer("/contents/0/label"),
        state.get("amount"),
        "text"
    );
    let clipboard = desk.run(&["inspect", "--emit", "clipboard"])?;
    assert_eq!(
        clipboard.get("contents"),
        Some(&json!([[0, 0], [3_657_600, 685_800]])),
        "media"
    );
    assert_eq!(
        hits.pointer("/contents/0/page"),
        clipboard.get("contents"),
        "hit page"
    );
    for kind in ["pdf", "print", "raster", "thumbnail"] {
        let bytes = desk.bytes(&["inspect", "--emit", kind])?;
        let prefix = if matches!(kind, "pdf" | "print") {
            b"%PDF"
        } else {
            b"\x89PNG"
        };
        assert_eq!(bytes.get(..4), Some(prefix.as_slice()), "{kind}");
    }
    Ok(())
}

#[scenario(path = "tests/features/exercise.feature")]
fn restart(case_dir: std::cell::OnceCell<Exercise>) -> Result<(), Failure> { Ok(()) }

#[rstest]
#[cfg_attr(not(coverage), ignore = "requires Weston, run make test-hosted")]
fn hosted(exercise: Result<Exercise, Failure>) -> Result<(), Failure> {
    let desk = exercise?;
    desk.run(&["create", "--hosted", "--binding", "rust"])?;
    let embedded = desk.run(&["insert", "--hosted"])?;
    desk.refused(
        &["save", "--minor", "1400", "--hosted", "--read-only"],
        "read-only",
    )?;
    assert_eq!(
        desk.run(&["inspect", "--hosted"])?,
        embedded,
        "denial mutated state"
    );
    desk.run(&["save", "--hosted", "--binding", "rust", "--minor", "1500"])?;
    let changed = desk.run(&["select", "--view", "sterling", "--hosted"])?;
    assert_eq!(
        changed.get("amount"),
        Some(&json!("GBP 15.00")),
        "selection"
    );
    assert_eq!(changed.get("source"), embedded.get("source"), "identity");
    assert_eq!(
        desk.run(&["inspect"])?,
        changed,
        "direct and hosted diverged"
    );
    Ok(())
}

#[rstest]
fn failures(exercise: Result<Exercise, Failure>) -> Result<(), Failure> {
    let desk = exercise?;
    desk.refused(&["insert"], "missing")?;
    desk.refused(&["inspect", "--emit", "pdf"], "create or restore")?;
    desk.refused(&["save", "--minor", "50"], "create or restore")?;
    desk.run(&["create"])?;
    desk.refused(&["select"], "insert once")?;
    desk.run(&["insert"])?;
    let saved = desk.run(&["save", "--minor", "-1500"])?;
    desk.refused(&["--binding", "offline", "inspect"], "load the currency")?;
    desk.refused(&["--read-only", "select"], "write access")?;
    desk.refused(&["--read-only", "save", "--minor", "100"], "read-only")?;
    desk.refused(
        &["--expected", &"02".repeat(16), "save", "--minor", "100"],
        "reload",
    )?;
    desk.refused(&["insert"], "insert once")?;
    desk.refused(&["--view", "unknown", "select"], "available currency")?;
    desk.refused(
        &["--expected", "bad", "save", "--minor", "100"],
        "hexadecimal",
    )?;
    desk.refused(&["--emit", "pdf", "create"], "with inspect")?;
    desk.refused(
        &["--declaration", "x", "--binding", "rust", "inspect"],
        "requires",
    )?;
    assert_eq!(desk.run(&["inspect"])?, saved, "committed state lost");
    Ok(())
}

#[rstest]
fn override_rate(exercise: Result<Exercise, Failure>) -> Result<(), Failure> {
    let desk = exercise?;
    let dir = cap_std::fs::Dir::open_ambient_dir(desk.0.path(), cap_std::ambient_authority())?;
    let declaration = include_str!("../../cabochon-currency/currency.selectors");
    dir.write("rate", declaration.replace("6/5", "2/1"))?;
    desk.run(&["create"])?;
    let shown = desk.run(&["insert", "--declaration", "rate"])?;
    assert_eq!(
        shown.get("amount"),
        Some(&json!("EUR 25.00")),
        "provider was hard-coded"
    );
    Ok(())
}

/// Replace only the selected body, leaving container validation intact.
#[rstest]
#[case(1, "stored amount")]
#[case(4, "check the placement")]
#[case(5, "check the placement")]
#[case(6, "check the placement")]
fn malformed(
    exercise: Result<Exercise, Failure>,
    #[case] byte: u8,
    #[case] reason: &str,
) -> Result<(), Failure> {
    use cabochon_enfilade::{ObjectId, Token};
    use cabochon_store::{Batch, LocalStore};
    let desk = exercise?;
    desk.run(&["create"])?;
    desk.run(&["insert"])?;
    let path = desk.0.path().to_str().ok_or("directory")?;
    let prior = {
        let mut store = LocalStore::open(path)?;
        let project = store.snapshot()?;
        let id = ObjectId::from_bytes([byte.min(4); 16])?;
        let parent = project.head(id).ok_or("head")?;
        let metadata = project.metadata(parent).ok_or("envelope")?.clone();
        let edit = damaged(id, parent, metadata, byte)?;
        store.commit(&Batch::new(vec![edit]), || true)?;
        store.snapshot()?
    };
    desk.refused(&["save", "--minor", "100"], reason)?;
    let after = LocalStore::open(path)?.snapshot()?;
    assert_eq!(
        prior.export(),
        after.export(),
        "failed open rewrote archive"
    );
    Ok(())
}

#[rstest]
#[cfg_attr(not(coverage), ignore = "requires a private Xvfb display")]
fn keyboard(exercise: Result<Exercise, Failure>) -> Result<(), Failure> {
    let desk = exercise?;
    let output = Command::new("timeout")
        .current_dir(desk.0.path())
        .env("XVFB_TEST_DISPLAY", "private")
        .args([
            "-k",
            "3",
            "35",
            "xvfb-run",
            "-n",
            "190",
            "-a",
            "bash",
            concat!(env!("CARGO_MANIFEST_DIR"), "/tests/keyboard.sh"),
            DESK,
        ])
        .output()?;
    assert_eq!(
        output.status.success(),
        true,
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let closed: Value = serde_json::from_slice(&output.stdout)?;
    assert_eq!(
        closed.get("amount"),
        Some(&json!("EUR 15.00")),
        "keyboard insertion"
    );
    assert_eq!(closed, desk.run(&["inspect"])?, "reopen");
    Ok(())
}

/// Distinguish a corrupt body, a substituted source and absent link metadata.
fn damaged(
    id: cabochon_enfilade::ObjectId,
    parent: cabochon_enfilade::Revision,
    mut metadata: cabochon_store::Metadata,
    byte: u8,
) -> Result<cabochon_store::Edit, Failure> {
    let bytes = match byte {
        5 => serde_json::to_vec(
            &json!({"view":"euro","follow":"head","id":vec![5;16],"source":vec![3;16]}),
        )?,
        6 => {
            metadata.links = Vec::new().into();
            Vec::new()
        }
        _ => vec![255; 32],
    };
    Ok(cabochon_store::Edit::replace(
        id,
        parent,
        cabochon_store::fresh()?,
        (metadata, bytes.into()),
    ))
}

#[rstest]
fn non_integral_default(exercise: Result<Exercise, Failure>) -> Result<(), Failure> {
    let desk = exercise?;
    let dir = cap_std::fs::Dir::open_ambient_dir(desk.0.path(), cap_std::ambient_authority())?;
    let source = include_str!("../../cabochon-currency/currency.selectors");
    dir.write(
        "other",
        source.replace("sterling", "pound").replace("6/5", "1/3"),
    )?;
    desk.refused(&["create", "--declaration", "other"], "rounding")?;
    let created = desk.run(&["create"])?;
    assert_eq!(
        created.get("amount"),
        Some(&json!("GBP 12.50")),
        "failed creation published"
    );
    Ok(())
}

#[rstest]
#[cfg(target_os = "linux")]
fn diagnostic_write_failure(exercise: Result<Exercise, Failure>) -> Result<(), Failure> {
    let desk = exercise?;
    let dev = cap_std::fs::Dir::open_ambient_dir("/dev", cap_std::ambient_authority())?;
    let sink = dev.open_with("full", cap_std::fs::OpenOptions::new().write(true))?;
    let status = Command::new(DESK)
        .arg("--project")
        .arg(desk.0.path())
        .args(["--binding", "offline", "inspect"])
        .stderr(sink.into_std())
        .status()?;
    assert_eq!(status.code(), Some(2), "diagnostic failure was swallowed");
    Ok(())
}
