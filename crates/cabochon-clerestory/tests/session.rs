//! Exercise the public session against a scripted shell.

#[path = "session/machine.rs"]
mod machine;
#[path = "session/presentation.rs"]
mod presentation;
mod support;

use std::sync::Arc;

use cabochon_clerestory::{
    shell::{HostShell, SessionWaker, ShellError, WakeToken, headless::mailbox},
    *,
};
use cabochon_escutcheon::CommandId;
use cabochon_substrate_testkit::MonospaceTextLayout;
use pretty_assertions::assert_eq;
use proptest::prelude::*;
use rstest::{fixture, rstest};
use support::{App, Error, Rig, resources};

#[fixture]
fn opened() -> Result<Rig, Error> {
    let app = App::default();
    Rig::new(app)
}

#[rstest]
fn startup(opened: Result<Rig, Error>) -> Result<(), Error> {
    let mut rig = opened?;
    let app = App {
        required: vec![CommandId("absent".into())],
        ..App::default()
    };
    let rejected = Session::new(app, resources()?, Arc::new(MonospaceTextLayout));
    if !matches!(rejected, Err(SessionError::Command(_))) {
        return Err("missing command accepted".into());
    }
    assert_eq!(
        rig.shell.windows.get(&rig.id).map(|w| w.title.as_str()),
        Some("Hello, Cabochon"),
        "localized title"
    );
    let duplicate = rig.session.open("hello", WindowId(1), &mut rig.shell);
    let absent = rig.session.open("absent", WindowId(2), &mut rig.shell);
    if !matches!(
        (duplicate, absent),
        (Err(SessionError::Duplicate), Err(SessionError::Unknown))
    ) {
        return Err("invalid opening".into());
    }
    assert_eq!(rig.shell.windows.len(), 1, "failed open leaked a window");
    Ok(())
}

#[rstest]
fn modal_routing(opened: Result<Rig, Error>) -> Result<(), Error> {
    let mut rig = opened?;
    rig.key("Tab")?;
    rig.key("F1")?;
    let first = rig.shell.log.back().cloned();
    assert_eq!(
        rig.session.focus(rig.id),
        Some(&Element::Dialog("about".into(), 0)),
        "missing modal owner"
    );
    rig.send(Input::Menu(0))?;
    rig.send(Input::Activate(Element::Body(0)))?;
    rig.key("Ctrl+Q")?;
    assert_eq!(rig.shell.log.len(), 1, "modal leaked input");
    rig.key("Escape")?;
    assert_eq!(
        rig.session.focus(rig.id),
        Some(&Element::Body(0)),
        "lost focus"
    );
    rig.send(Input::Menu(2))?;
    rig.key("Enter")?;
    assert_eq!(
        rig.shell.log.back(),
        first.as_ref(),
        "activation path changed dispatch"
    );
    rig.key("Space")?;
    assert_eq!(rig.session.overlay(rig.id), None, "dialog OK left overlay");
    Ok(())
}

#[rstest]
fn menu_navigation(opened: Result<Rig, Error>) -> Result<(), Error> {
    let mut rig = opened?;
    rig.send(Input::Menu(0))?;
    rig.send(Input::Activate(Element::Item(0, 1)))?;
    rig.key("Down")?;
    assert_eq!(
        rig.session.focus(rig.id),
        Some(&Element::Item(0, 2)),
        "disabled item reached"
    );
    rig.key("Up")?;
    rig.key("Left")?;
    assert_eq!(
        rig.session.overlay(rig.id),
        Some(&Overlay::Menu(2)),
        "previous menu"
    );
    rig.key("Right")?;
    rig.key("F1")?;
    rig.key("Escape")?;
    rig.key("Ctrl+P")?;
    assert_eq!(rig.shell.log.len(), 0, "inactive dispatch");
    rig.key("Ctrl+I")?;
    rig.key("Shift+Tab")?;
    assert_eq!(
        rig.session.focus(rig.id),
        Some(&Element::Body(1)),
        "hidden inspector"
    );
    Ok(())
}

#[rstest]
fn multiple_windows(opened: Result<Rig, Error>) -> Result<(), Error> {
    let mut rig = opened?;
    let second = rig.session.open("hello", WindowId(2), &mut rig.shell)?;
    rig.send(Input::Focused(false))?;
    rig.key("Tab")?;
    assert_eq!(
        rig.session.focus(rig.id),
        Some(&Element::Canvas),
        "inactive window took input"
    );
    assert_eq!(
        rig.send(Input::Close)?,
        SessionStatus::Running,
        "closed sibling"
    );
    if !matches!(rig.key("Tab"), Err(SessionError::Unknown)) {
        return Err("stale input accepted".into());
    }
    rig.id = second;
    assert_eq!(rig.key("Ctrl+Q")?, SessionStatus::Finished, "quit");
    assert_eq!(
        rig.shell.close_window(second),
        Err(ShellError::Closed),
        "duplicate close"
    );
    Ok(())
}

#[rstest]
fn veto_and_wake() -> Result<(), Error> {
    let mut rig = Rig::new(App {
        veto: true,
        ..App::default()
    })?;
    assert_eq!(
        rig.send(Input::Close)?,
        SessionStatus::Running,
        "ignored veto"
    );
    let (sender, queue) = mailbox();
    for i in 0..32 {
        sender.wake(WakeToken(i))?;
    }
    assert_eq!(
        sender.wake(WakeToken(32)),
        Err(ShellError::Delivery),
        "full queue"
    );
    rig.session
        .handle(HostEvent::Woken(queue.recv()?), &mut rig.shell)?;
    assert_eq!(
        rig.session.application().token,
        Some(WakeToken(0)),
        "wrong wake token"
    );
    drop(queue);
    assert_eq!(
        sender.wake(WakeToken(0)),
        Err(ShellError::Closed),
        "closed queue"
    );
    Ok(())
}

#[rstest]
fn bounded_transcript(opened: Result<Rig, Error>) -> Result<(), Error> {
    let mut rig = opened?;
    for _ in 0..257 {
        rig.key("Ctrl+E")?;
    }
    assert_eq!(rig.shell.log.len(), 256, "growing transcript");
    Ok(())
}

proptest! {
    #[test]
    fn first_responder(mask in proptest::array::uniform3(any::<bool>())){
        let chain=[Responder::Focused(Element::Canvas),Responder::Window,Responder::Application];
        let accept=chain.iter().zip(mask).filter(|(_,yes)|*yes).map(|(id,_)|id.clone()).collect();
        let app=App{accept,..App::default()};
        let mut rig=Rig::new(app).map_err(|_|TestCaseError::fail("fixture"))?;
        rig.key("Ctrl+E").map_err(|_|TestCaseError::fail("export"))?;
        let count=mask.iter().position(|yes|*yes).map_or(3,|i|i+1);
        prop_assert_eq!(rig.session.application().offers.as_slice(),chain.get(..count).unwrap_or_default());
    }
}

#[rstest]
fn pointer_targets() -> Result<(), Error> {
    let mut rig = Rig::new(App {
        required: vec![CommandId("app.about".into())],
        ..App::default()
    })?;
    rig.send(Input::Menu(usize::MAX))?;
    rig.send(Input::Availability(Element::Body(99), Availability::Hidden))?;
    rig.send(Input::Activate(Element::Canvas))?;
    assert_eq!(rig.session.overlay(rig.id), None, "unknown menu opened");
    assert_eq!(rig.shell.log.len(), 0, "canvas dispatched command");
    rig.send(Input::Activate(Element::Body(1)))?;
    assert_eq!(
        rig.session.overlay(rig.id),
        Some(&Overlay::Dialog("about".into())),
        "button ignored"
    );
    rig.key("Escape")?;
    assert_eq!(
        rig.session.focus(rig.id),
        Some(&Element::Body(1)),
        "pointer focus lost"
    );
    Ok(())
}

#[rstest]
fn optional_inspector() -> Result<(), Error> {
    let mut bundle = resources()?;
    let window = bundle
        .declarations
        .windows
        .get_mut("hello")
        .ok_or("window")?;
    window.inspector = None;
    let mut session = Session::new(App::default(), bundle, Arc::new(MonospaceTextLayout))?;
    let mut shell = cabochon_clerestory::shell::headless::HeadlessShell::default();
    let id = session.open("hello", WindowId(1), &mut shell)?;
    let mut duplicate = cabochon_clerestory::shell::headless::HeadlessShell::default();
    if !matches!(
        session.open("hello", WindowId(2), &mut duplicate),
        Err(SessionError::Duplicate)
    ) {
        return Err("overwrote existing window".into());
    }
    session.handle(
        HostEvent::Window(id, Input::Key("Shift+Tab".into(), None)),
        &mut shell,
    )?;
    assert_eq!(
        session.focus(id),
        Some(&Element::Body(1)),
        "absent inspector reachable"
    );
    Ok(())
}
