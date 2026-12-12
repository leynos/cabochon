//! Check observable effects across configuration and failed delivery.

use std::sync::Arc;

use cabochon_clerestory::{
    shell::{Dispatch, FrameUpdate, HostShell, HostWindowId, ShellError, WindowSpec},
    *,
};
use cabochon_lapidary::{Emu, Point, Rect, Scale120, scene::Scene};
use pretty_assertions::assert_eq;
use rstest::rstest;

use crate::support::{App, Error, Rig};

/// Configure at a non-integer scale.
fn configure() -> Result<Input, Error> {
    Ok(Input::Configure(
        DeviceSize {
            width: 640,
            height: 480,
        },
        Scale120::new(150).ok_or("scale")?,
    ))
}

#[rstest]
#[case(0, 0)]
#[case(1, 1)]
#[case(66, 1)]
fn presentation(#[case] invalidate: usize, #[case] count: usize) -> Result<(), Error> {
    let mut rig = Rig::new(App {
        frame: Some(document()?),
        invalidate,
        ..App::default()
    })?;
    rig.send(configure()?)?;
    let initial = rig.shell.frames.get(&rig.id).ok_or("no frame")?.clone();
    assert_eq!(initial.mapping.scale.steps(), 150, "lost fractional scale");
    assert_eq!(
        initial.damage.regions,
        vec![initial.scene.media()],
        "first presentation"
    );
    rig.key("Ctrl+E")?;
    let next = rig.shell.frames.get(&rig.id).ok_or("missing update")?;
    assert_eq!(next.damage.regions.len(), count, "explicit invalidation");
    rig.send(Input::Redraw)?;
    assert_eq!(
        rig.shell.frames.get(&rig.id),
        Some(&initial),
        "exposed surface"
    );
    rig.send(Input::Close)?;
    assert_eq!(
        rig.shell.present(rig.id, &initial),
        Err(ShellError::Closed),
        "presented after close"
    );
    Ok(())
}

/// An adapter unable to deliver another frame or close a window.
struct Broken;
impl HostShell for Broken {
    fn open_window(&mut self, _: &WindowSpec) -> Result<HostWindowId, ShellError> {
        Err(ShellError::Delivery)
    }
    fn present(&mut self, _: HostWindowId, _: &FrameUpdate) -> Result<(), ShellError> {
        Err(ShellError::Delivery)
    }
    fn dispatched(&mut self, _: HostWindowId, _: Dispatch) {}
    fn close_window(&mut self, _: HostWindowId) -> Result<(), ShellError> {
        Err(ShellError::Delivery)
    }
}

#[rstest]
fn retry_redraw() -> Result<(), Error> {
    let mut rig = Rig::new(App {
        frame: Some(document()?),
        invalidate: 1,
        ..App::default()
    })?;
    rig.send(configure()?)?;
    let event = HostEvent::Window(rig.id, Input::Key("Ctrl+E".into(), None));
    let failure = rig.session.handle(event, &mut Broken);
    if !matches!(failure, Err(SessionError::Host(ShellError::Delivery))) {
        return Err("lost delivery error".into());
    }
    let offers = rig.session.application().offers.clone();
    assert_eq!(offers.len(), 3, "did not reach application");
    rig.send(Input::Redraw)?;
    assert_eq!(rig.session.application().offers, offers, "replayed command");
    let close = HostEvent::Window(rig.id, Input::Close);
    if rig.session.handle(close, &mut Broken).is_ok() {
        return Err("lost close failure".into());
    }
    assert_eq!(
        rig.send(Input::Close)?,
        SessionStatus::Finished,
        "lost window on retry"
    );
    Ok(())
}
/// Minimal page with an observable media rectangle.
pub fn document() -> Result<ContentFrame, Error> {
    let side = Emu::from(1000);
    let page = Rect::new(Point::ORIGIN, Point { x: side, y: side })?;
    Ok(ContentFrame {
        scene: Arc::new(Scene::blank(page)),
        revision: ContentRevision(1),
    })
}

#[rstest]
fn no_content() -> Result<(), Error> {
    let mut rig = Rig::new(App::default())?;
    rig.send(configure()?)?;
    assert_eq!(rig.shell.frames.len(), 1, "missing window furniture");
    Ok(())
}
