//! Drive the compiled application through real Parley and the reference shell.

#[path = "furniture/embedded.rs"]
mod embedded;
#[path = "furniture/layout.rs"]
mod layout;
mod support;
use std::{cell::RefCell, sync::Arc};

use cabochon_burin::ParleyTextLayout;
use cabochon_clerestory::{
    shell::{FrameUpdate, headless::HeadlessShell},
    *,
};
use cabochon_escutcheon::{DirectorySource, LocaleChain, compile};
use cabochon_fonts::{ARABIC, CANADIAN, CHINESE, HEBREW, LATIN};
use cabochon_lapidary::{Content, Scale120, resolve};
use pretty_assertions::assert_eq;
use rstest::{fixture, rstest};
use rstest_bdd_macros::{given, scenario, then, when};
use support::{App, Error, Rig};

/// Use the same fallback collection for both content and window text.
fn fonts() -> Result<ParleyTextLayout, Error> {
    Ok(ParleyTextLayout::new(
        [LATIN, ARABIC, HEBREW, CHINESE, CANADIAN]
            .into_iter()
            .map(Arc::from)
            .collect(),
    )?)
}

/// Render a wide window, leaving space for exaggerated test locales.
fn start(tag: &str) -> Result<Rig, Error> {
    let source = DirectorySource::open("../cabochon-escutcheon/tests/fixtures/hello-window")?;
    let bundle = compile(&source, &LocaleChain::new(&[tag])?)?;
    let app = App {
        greeting: Some(String::new()),
        ..App::default()
    };
    let mut session = Session::new(app, bundle, Arc::new(fonts()?))?;
    let mut shell = HeadlessShell::default();
    let id = session.open("hello", WindowId(1), &mut shell)?;
    let mut rig = Rig { session, shell, id };
    rig.send(Input::Configure(
        DeviceSize {
            width: 1280,
            height: 640,
        },
        Scale120::new(120).ok_or("invalid scale")?,
    ))?;
    Ok(rig)
}

/// Record fallible setup without mutating global state.
#[fixture]
fn state() -> RefCell<Option<Rig>> {
    // The Given step installs a real session.
    RefCell::new(None)
}

#[given("a window with the bundled fonts")]
fn open(state: &RefCell<Option<Rig>>) -> Result<(), Error> {
    state.replace(Some(start("en-GB")?));
    Ok(())
}

/// Last published frame for the active window.
fn frame(rig: &Rig) -> Result<&FrameUpdate, Error> {
    rig.shell
        .frames
        .get(&rig.id)
        .ok_or_else(|| "missing presentation".into())
}

/// Traverse the structural parents in presentation order.
fn nodes(root: &AccessibleNode) -> Vec<&AccessibleNode> {
    let mut items = vec![root];
    for child in &root.children {
        items.extend(nodes(child));
    }
    items
}

#[then("the canvas and menus have named controls")]
fn controls(state: &RefCell<Option<Rig>>) -> Result<(), Error> {
    let guard = state.borrow();
    let rig = guard.as_ref().ok_or("missing fixture")?;
    let current = frame(rig)?;
    let all = nodes(&current.accessibility.root);
    for role in [
        Role::Window,
        Role::MenuBar,
        Role::MenuItem,
        Role::Canvas,
        Role::Button,
        Role::TextInput,
    ] {
        assert_eq!(all.iter().any(|n| n.role == role), true, "missing {role:?}");
    }
    assert_eq!(
        all.iter().filter(|n| n.focused).count(),
        1,
        "multiple focus owners"
    );
    assert_eq!(
        all.iter().any(|n| n.action.is_some() && n.name.is_empty()),
        false,
        "unnamed action"
    );
    let canvas = all
        .iter()
        .find(|n| n.role == Role::Canvas)
        .ok_or("missing canvas")?;
    assert_eq!(
        nodes(canvas)
            .iter()
            .any(|n| n.name == "Hello, Cabochon" && n.role == Role::Label),
        true,
        "missing greeting"
    );
    Ok(())
}

#[when("About opens by shortcut and then by menu")]
fn about(state: &RefCell<Option<Rig>>) -> Result<(), Error> {
    let mut guard = state.borrow_mut();
    let rig = guard.as_mut().ok_or("fixture")?;
    rig.key("F1")?;
    for _ in 0..5 {
        rig.key("Tab")?;
        assert_eq!(
            rig.session.focus(rig.id),
            Some(&Element::Dialog("about".into(), 0)),
            "escaped dialog"
        );
    }
    rig.key("Escape")?;
    for name in ["Help", "About"] {
        let root = &frame(rig)?.accessibility.root;
        let control = nodes(root)
            .into_iter()
            .find(|n| n.name == name && matches!(n.role, Role::Menu | Role::MenuItem))
            .ok_or("menu entry")?;
        let point = control.bounds.ok_or("hidden entry")?.min();
        let input = root.hit(point).ok_or("missing hit")?;
        rig.send(input)?;
    }
    rig.key("Escape")?;
    Ok(())
}

#[then("both routes dispatch alike and restore focus")]
fn dispatch(state: &RefCell<Option<Rig>>) -> Result<(), Error> {
    let guard = state.borrow();
    let rig = guard.as_ref().ok_or("fixture")?;
    let records = rig
        .shell
        .log
        .iter()
        .filter(|(_, d)| d.command.0 == "app.about")
        .collect::<Vec<_>>();
    assert_eq!(records.len(), 2, "missing About dispatch");
    assert_eq!(records.first(), records.last(), "different dispatch");
    assert_eq!(
        rig.session.focus(rig.id),
        Some(&Element::Canvas),
        "lost keyboard focus"
    );
    Ok(())
}

#[when("the greeting field composes and commits Chinese text")]
fn compose(state: &RefCell<Option<Rig>>) -> Result<(), Error> {
    let mut guard = state.borrow_mut();
    let rig = guard.as_mut().ok_or("fixture")?;
    rig.key("Shift+Tab")?;
    rig.send(Input::Ime(ImeEvent::Enabled))?;
    rig.send(Input::Ime(ImeEvent::Preedit("ni".into(), 2)))?;
    assert_eq!(
        rig.session.field(rig.id).map(Field::preview),
        Some(("ni".into(), 2)),
        "preview"
    );
    assert_eq!(
        rig.session.application().greeting.as_deref(),
        Some(""),
        "draft leaked"
    );
    let cursor = frame(rig)?.cursor.ok_or("missing cursor")?;
    assert_eq!(cursor.right > cursor.left, true, "empty cursor");
    rig.send(Input::Ime(ImeEvent::Commit("你".into())))?;
    Ok(())
}

#[then("only the committed greeting reaches the document")]
fn committed(state: &RefCell<Option<Rig>>) -> Result<(), Error> {
    let guard = state.borrow();
    let rig = guard.as_ref().ok_or("fixture")?;
    let document = resolve(&frame(rig)?.document, &fonts()?)?;
    let labels = document
        .items()
        .iter()
        .filter_map(|item| match &item.content {
            Content::Text(text, _) => Some(text.run.text.as_str()),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(
        labels,
        [
            "你",
            "Export this page to compare the screen and print versions.",
            "Export",
            "About"
        ],
        "document changed"
    );
    Ok(())
}

#[scenario(path = "tests/features/furniture.feature")]
fn furniture(state: RefCell<Option<Rig>>) -> Result<(), Error> { Ok(()) }

#[rstest]
#[case("en-GB")]
#[case("en-XA")]
#[case("ar-XB")]
fn dialog_layout(#[case] tag: &str) -> Result<(), Error> {
    let mut rig = start(tag)?;
    rig.key("F1")?;
    let root = &frame(&rig)?.accessibility.root;
    let dialog = root
        .children
        .iter()
        .find(|node| node.role == Role::Dialog)
        .ok_or("missing dialog")?;
    let bounds = dialog.bounds.ok_or("missing bounds")?;
    let mut geometry = Vec::new();
    for node in nodes(dialog) {
        let rect = node.bounds.ok_or("unplaced")?;
        assert_eq!(bounds.contains(rect.min()), true, "outside dialog");
        assert_eq!(
            rect.max().x <= bounds.max().x && rect.max().y <= bounds.max().y,
            true,
            "overflow"
        );
        geometry.push((
            node.role,
            rect.min().x.to_emu(),
            rect.min().y.to_emu(),
            rect.max().x.to_emu(),
            rect.max().y.to_emu(),
        ));
    }
    insta::assert_debug_snapshot!(format!("dialog-{tag}"), geometry);
    Ok(())
}

#[rstest]
fn rejected_edit() -> Result<(), Error> {
    let mut rig = Rig::new(App {
        greeting: Some(String::new()),
        ..App::default()
    })?;
    rig.key("Shift+Tab")?;
    let rejected = rig.send(Input::Text("forbidden".into()));
    if !matches!(rejected, Err(SessionError::Edit(EditError::Rejected))) {
        return Err("lost model refusal".into());
    }
    assert_eq!(
        rig.session.field(rig.id).map(Field::preview),
        Some((String::new(), 0)),
        "failed edit moved caret"
    );
    rig.send(Input::Text("ab".into()))?;
    rig.key("Left")?;
    rig.key("Backspace")?;
    assert_eq!(
        rig.session.application().greeting.as_deref(),
        Some("b"),
        "edit missing"
    );
    rig.send(Input::Focused(false))?;
    assert_eq!(
        rig.session.field(rig.id),
        None,
        "inactive composition survived"
    );
    Ok(())
}
