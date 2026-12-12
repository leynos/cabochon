//! Observe resource selection and menu export at the executable boundary.

use std::cell::OnceCell;

use pretty_assertions::assert_eq;
use rstest::fixture;
use rstest_bdd_macros::{given, scenario, then, when};

use super::{Error, Workspace, workspace};

#[fixture]
fn transcript() -> OnceCell<String> {
    // A scenario captures one invocation.
    OnceCell::new()
}

#[given("an empty working directory")]
fn empty(workspace: &Workspace) -> Result<(), Error> {
    assert_eq!(workspace.dir.entries()?.count(), 0, "unexpected files");
    Ok(())
}

#[given("a resource directory with a translated title")]
fn translated(workspace: &Workspace) -> Result<(), Error> {
    let dir = &workspace.dir;
    dir.create_dir_all("resources/locales/en-GB")?;
    dir.create_dir("resources/icons")?;
    dir.write(
        "resources/hello.escutcheon.kdl",
        include_str!("../../resources/hello.escutcheon.kdl"),
    )?;
    dir.write(
        "resources/icons/hello.svg",
        include_str!("../../resources/icons/hello.svg"),
    )?;
    dir.write(
        "resources/locales/en-GB/hello.ftl",
        include_str!("../../resources/locales/en-GB/hello.ftl").replacen(
            "title = Hello, Cabochon",
            "title = Bonjour",
            1,
        ),
    )?;
    Ok(())
}

#[when("the headless application presents its first frame")]
fn first(workspace: &Workspace, transcript: &OnceCell<String>) -> Result<(), Error> {
    let output = workspace.invoke(
        &[
            "run",
            "--shell",
            "headless",
            "--locale",
            "en-GB",
            "--exit-after-first-frame",
            "--fonts",
            "bundled",
        ],
        true,
    )?;
    transcript.set(output).map_err(|_| "already ran".into())
}

#[when("the same executable opens that directory")]
fn override_bundle(workspace: &Workspace, transcript: &OnceCell<String>) -> Result<(), Error> {
    let output = workspace.invoke(
        &[
            "run",
            "--shell",
            "headless",
            "--locale",
            "en-GB",
            "--resources",
            "resources",
            "--fonts",
            "bundled",
        ],
        true,
    )?;
    transcript.set(output).map_err(|_| "already ran".into())
}

#[then("the window and menus have the bundled names")]
fn summary(transcript: &OnceCell<String>) -> Result<(), Error> {
    let out = transcript.get().ok_or("transcript")?;
    insta::assert_snapshot!(out);
    assert_eq!(out.contains("Hello, Cabochon"), true, "title");
    Ok(())
}

#[then("the presented title is Bonjour")]
fn bonjour(transcript: &OnceCell<String>) -> Result<(), Error> {
    assert_eq!(
        transcript
            .get()
            .ok_or("transcript")?
            .contains("window=\"Bonjour\""),
        true,
        "external title"
    );
    Ok(())
}

#[when("the user chooses Export in the File menu")]
fn export(workspace: &Workspace) -> Result<(), Error> {
    let text = workspace.script("menu 0\nitem 0 0\nkey Ctrl+Q", "en-GB")?;
    assert_eq!(
        text.contains("command=content.export outcome=Handled"),
        true,
        "menu dispatch"
    );
    Ok(())
}

#[then("the directory holds the document bundle")]
fn complete(workspace: &Workspace) -> Result<(), Error> { workspace.check_bundle() }

#[scenario(path = "tests/features/hello_window.feature", index = 0)]
fn embedded(
    workspace: Result<Workspace, Error>,
    transcript: OnceCell<String>,
) -> Result<(), Error> {
    Ok(())
}

#[scenario(path = "tests/features/hello_window.feature", index = 1)]
fn external(
    workspace: Result<Workspace, Error>,
    transcript: OnceCell<String>,
) -> Result<(), Error> {
    Ok(())
}

#[scenario(path = "tests/features/hello_window.feature", index = 2)]
fn menu_export(workspace: Result<Workspace, Error>) -> Result<(), Error> { Ok(()) }
