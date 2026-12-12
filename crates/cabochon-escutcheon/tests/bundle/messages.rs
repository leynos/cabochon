//! Behavioural checks for localization through the compiled command catalogue.
use cabochon_escutcheon::*;
use pretty_assertions::assert_eq;
use rstest::fixture;
use rstest_bdd_macros::{given, scenario, then, when};

use super::{Error, source};

#[fixture]
fn result() -> std::cell::OnceCell<ResourceBundle> {
    // Each scenario publishes once and shares the result between assertions.
    std::cell::OnceCell::new()
}

#[given("an incomplete French translation")]
fn french(source: &MemorySource) -> Result<(), Error> {
    let text = source.read(&ResourcePath::new("locales/fr/hello.ftl")?)?;
    assert_eq!(text.contains("about-title"), false, "fixture complete");
    Ok(())
}

#[when("the application opens in French")]
fn opening(
    source: &MemorySource,
    result: &std::cell::OnceCell<ResourceBundle>,
) -> Result<(), Error> {
    result
        .set(compile(source, &LocaleChain::new(&["fr"])?)?)
        .map_err(|_| "already compiled".into())
}

#[then("the File menu shows Fichier with Ctrl+Q for Quit")]
fn menu(result: &std::cell::OnceCell<ResourceBundle>) -> Result<(), Error> {
    let app = result.get().ok_or("missing bundle")?;
    let file = app
        .declarations
        .menus
        .get("main")
        .and_then(|bar| bar.first())
        .ok_or("missing File menu")?;
    assert_eq!(
        app.lookup(&file.label, &MessageArgs::new())?.text,
        "Fichier",
        "menu name"
    );
    let quit = file.items.last().ok_or("empty menu")?;
    assert_eq!(quit.0, "app.quit", "Quit missing");
    let key = app
        .declarations
        .commands
        .get(quit)
        .and_then(|c| c.shortcuts.first())
        .ok_or("missing shortcut")?;
    assert_eq!(key.to_string(), "Ctrl+Q", "Quit shortcut");
    Ok(())
}

#[then("the About title falls back to English")]
fn about(result: &std::cell::OnceCell<ResourceBundle>) -> Result<(), Error> {
    let app = result.get().ok_or("missing bundle")?;
    let (_, panel) = app
        .declarations
        .dialogs
        .get("about")
        .ok_or("missing dialog")?;
    let title = app.lookup(&panel.title, &MessageArgs::new())?;
    assert_eq!(
        (title.text.as_str(), title.fallback),
        ("About Hello", true),
        "fallback"
    );
    Ok(())
}

#[scenario(path = "tests/features/messages.feature")]
fn french_window(
    source: Result<MemorySource, ResourceReadError>,
    result: std::cell::OnceCell<ResourceBundle>,
) -> Result<(), Error> {
    Ok(())
}
