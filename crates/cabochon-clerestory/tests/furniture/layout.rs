//! Generate panel arrangements, checking containment through the host boundary.

use std::sync::Arc;

use cabochon_clerestory::{
    shell::{FrameUpdate, headless::HeadlessShell},
    *,
};
use cabochon_escutcheon::{Align, CommandId, Control, ControlKind};
use cabochon_lapidary::Scale120;
use cabochon_substrate_testkit::MonospaceTextLayout;
use proptest::prelude::*;
use rstest::rstest;

use crate::{
    nodes,
    support::{App, Error, resources},
};

/// Build a fixture panel with variable width and depth.
fn control(kind: ControlKind, children: Vec<Control>) -> Control {
    Control {
        kind,
        children,
        accessible: cabochon_escutcheon::Accessible::default(),
    }
}

/// Construct independent rows of activatable controls.
fn row(count: usize) -> Control {
    let controls = (0..count)
        .map(|_| {
            control(
                ControlKind::Button {
                    command: CommandId("app.about".into()),
                    default: false,
                    cancel: false,
                },
                vec![],
            )
        })
        .collect();
    control(ControlKind::Row(Align::Centre), controls)
}

/// Measure generated declarations twice to catch layout drift.
fn render(lengths: &[usize]) -> Result<FrameUpdate, Error> {
    let mut bundle = resources()?;
    let window = bundle
        .declarations
        .windows
        .get_mut("hello")
        .ok_or("window")?;
    let mut rows = lengths.iter().copied().map(row).collect::<Vec<_>>();
    rows.push(control(ControlKind::Separator, vec![]));
    rows.push(control(ControlKind::Spacer, vec![]));
    window.panel.root = control(ControlKind::Column, rows);
    window.status = None;
    window.inspector = None;
    let mut session = Session::new(App::default(), bundle, Arc::new(MonospaceTextLayout))?;
    let mut shell = HeadlessShell::default();
    let id = session.open("hello", WindowId(1), &mut shell)?;
    let input = Input::Configure(
        DeviceSize {
            width: 1200,
            height: 800,
        },
        Scale120::new(120).ok_or("scale")?,
    );
    session.handle(HostEvent::Window(id, input), &mut shell)?;
    let initial = shell.frames.remove(&id).ok_or("missing frame")?;
    session.handle(HostEvent::Window(id, Input::Redraw), &mut shell)?;
    if shell.frames.get(&id) != Some(&initial) {
        return Err("indeterministic layout".into());
    }
    Ok(initial)
}

/// Half-open siblings can share an edge.
fn contained(parent: &AccessibleNode) -> bool {
    let Some(outer) = parent.bounds else {
        return false;
    };
    let boxes = parent
        .children
        .iter()
        .filter_map(|n| n.bounds)
        .collect::<Vec<_>>();
    for (i, b) in boxes.iter().enumerate() {
        let inside =
            outer.contains(b.min()) && b.max().x <= outer.max().x && b.max().y <= outer.max().y;
        let overlaps = boxes.iter().take(i).any(|a| {
            let x = a.min().x < b.max().x && b.min().x < a.max().x;
            let y = a.min().y < b.max().y && b.min().y < a.max().y;
            x && y
        });
        if !inside || overlaps {
            return false;
        }
    }
    true
}

proptest! {
    #[test]
    fn disjoint_flow(lengths in proptest::collection::vec(1usize..7,1..6)){
        let frame=render(&lengths).map_err(|e|TestCaseError::fail(e.to_string()))?;
        let canvas=frame.accessibility.root.children.iter().find(|n|n.role==Role::Canvas).ok_or_else(||TestCaseError::fail("missing document"))?;
        let all=nodes(canvas);
        prop_assert!(all.iter().all(|node|contained(node)));
        let buttons=all.iter().filter(|n|n.role==Role::Button);
        prop_assert_eq!(buttons.clone().count(),lengths.iter().sum::<usize>());
        prop_assert!(buttons.clone().all(|n|n.name=="About" && n.action.is_some()));
        prop_assert_eq!(frame.scene.hits().len(),buttons.count());
    }
}

#[rstest]
fn oversized_row() {
    let error = render(&[800]).expect_err("accepted unbounded layout");
    pretty_assertions::assert_eq!(
        error.to_string(),
        "invalid furniture geometry",
        "wrong rejection"
    );
}

#[rstest]
#[case(None)]
#[case(Some("absent"))]
fn missing_name(#[case] name: Option<&str>) -> Result<(), Error> {
    let mut bundle = resources()?;
    let mut field = control(ControlKind::TextField("unbound".into()), vec![]);
    field.accessible.label = name.map(|key| cabochon_escutcheon::StringKey(key.into()));
    bundle
        .declarations
        .windows
        .get_mut("hello")
        .ok_or("window")?
        .panel
        .root = field;
    let mut session = Session::new(App::default(), bundle, Arc::new(MonospaceTextLayout))?;
    let mut shell = HeadlessShell::default();
    let window = session.open("hello", WindowId(1), &mut shell)?;
    let input = Input::Configure(
        DeviceSize {
            width: 640,
            height: 480,
        },
        Scale120::new(120).ok_or("scale")?,
    );
    let failure = session.handle(HostEvent::Window(window, input), &mut shell);
    if !matches!(
        failure,
        Err(SessionError::Layout | SessionError::Message(_))
    ) {
        return Err("allowed unnamed field".into());
    }
    pretty_assertions::assert_eq!(shell.frames.len(), 0, "published inaccessible frame");
    Ok(())
}
