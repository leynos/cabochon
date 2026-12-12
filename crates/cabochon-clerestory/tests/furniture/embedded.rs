//! Embed an annotated document and exercise the default read-only application.

use std::sync::Arc;

use cabochon_clerestory::{
    shell::{WakeToken, headless::HeadlessShell},
    *,
};
use cabochon_escutcheon::{CommandId, StandardDialogKind};
use cabochon_lapidary::{
    Scale120,
    scene::{Annotation, Scene, SemanticRole},
};
use cabochon_substrate_testkit::MonospaceTextLayout;
use pretty_assertions::assert_eq;
use rstest::rstest;

use crate::{
    frame,
    nodes,
    start,
    support::{Error, resources},
};

struct ReadOnly(Arc<Scene>);

impl Application for ReadOnly {
    fn commands(&self) -> &[CommandId] { &[] }
    fn enabled(&self, id: &CommandId) -> bool { id.0 != "content.print" }
    fn handle_command(&mut self, _: &CommandId, _: &mut CommandContext) -> CommandOutcome {
        CommandOutcome::Dialog(StandardDialogKind::Alert)
    }
    fn content(&self, _: &ViewContext) -> Option<ContentFrame> {
        Some(ContentFrame {
            scene: self.0.clone(),
            revision: ContentRevision(1),
        })
    }
    fn inspector(&self, _: WindowId) -> Option<InspectorModel> {
        Some(InspectorModel::from([(
            "greeting".into(),
            "Read only".into(),
        )]))
    }
}

/// Host an existing document as content in a second window.
fn read_only() -> Result<Session<ReadOnly>, Error> {
    let origin = start("en-GB")?;
    let mut scene = frame(&origin)?.document.scene.as_ref().clone();
    scene.root.annotation = Some(Annotation {
        role: SemanticRole::Group,
        label: "Embedded".into(),
    });
    let mut bundle = resources()?;
    bundle
        .declarations
        .dialogs
        .get_mut("about")
        .ok_or("dialog")?
        .0 = StandardDialogKind::Alert;
    Ok(Session::new(
        ReadOnly(Arc::new(scene)),
        bundle,
        Arc::new(MonospaceTextLayout),
    )?)
}

#[rstest]
fn embedded_content() -> Result<(), Error> {
    let mut session = read_only()?;
    let mut shell = HeadlessShell::default();
    let id = session.open("hello", WindowId(1), &mut shell)?;
    let size = DeviceSize {
        width: 1600,
        height: 900,
    };
    let config = Input::Configure(size, Scale120::new(120).ok_or("scale")?);
    session.handle(HostEvent::Window(id, config), &mut shell)?;
    session.handle(HostEvent::Woken(WakeToken(2)), &mut shell)?;
    let root = &shell.frames.get(&id).ok_or("no frame")?.accessibility.root;
    let group = nodes(root)
        .into_iter()
        .find(|n| n.name == "Embedded")
        .ok_or("lost content")?;
    assert_eq!(group.children.is_empty(), false, "content lost descendants");
    session.handle(
        HostEvent::Window(id, Input::Focus(Element::Inspector(0))),
        &mut shell,
    )?;
    let result = session.handle(
        HostEvent::Window(id, Input::Text("edit".into())),
        &mut shell,
    );
    if !matches!(result, Err(SessionError::Edit(EditError::Rejected))) {
        return Err("edited read-only field".into());
    }
    assert_eq!(
        session.field(id).map(Field::value),
        Some("Read only"),
        "rejected field changed"
    );
    session.handle(
        HostEvent::Window(id, Input::Key("F1".into(), None)),
        &mut shell,
    )?;
    let current = &shell
        .frames
        .get(&id)
        .ok_or("missing alert frame")?
        .accessibility
        .root;
    assert_eq!(
        nodes(current).iter().any(|n| n.role == Role::Alert),
        true,
        "alert role"
    );
    Ok(())
}

#[rstest]
fn disabled_and_hidden() -> Result<(), Error> {
    let mut rig = start("en-GB")?;
    rig.send(Input::Availability(Element::Body(0), Availability::Hidden))?;
    rig.send(Input::Menu(0))?;
    let root = &frame(&rig)?.accessibility.root;
    let all = nodes(root);
    let print = all.iter().find(|n| n.name == "Print").ok_or("Print")?;
    assert_eq!(
        all.iter()
            .any(|n| n.name == "Export" && n.role == Role::Button),
        false,
        "hidden button"
    );
    assert_eq!(print.enabled, false, "inactive command");
    let point = print.bounds.ok_or("menu")?.min();
    assert_eq!(print.hit(point), None, "disabled item exposes activation");
    Ok(())
}
