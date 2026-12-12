//! Exercise repeated embeddings at the Lapidary boundary.

use std::{cell::RefCell, sync::Arc};

use cabochon_lapidary::{
    Emu,
    Point,
    Rect,
    Transform,
    scene::{LayerId, Node, NodeId, OpaqueOrigin, Scene, SceneError, Subscene},
};
use rstest::fixture;
use rstest_bdd_macros::{given, scenario, then, when};

/// Share only the assembled page and the result of validation between steps.
#[derive(Default)]
struct Composition {
    /// Parent and both placements.
    page: Option<Scene>,
    /// Absent until the validation step.
    result: Option<Result<(), SceneError>>,
}

/// Begin each scenario with no page.
#[fixture]
fn composition() -> RefCell<Composition> {
    let empty = Composition::default();
    RefCell::new(empty)
}

#[given("a page with two placements of the same child")]
fn place(composition: &RefCell<Composition>) -> Result<(), Box<dyn std::error::Error>> {
    let side = Emu::from_inches(1)?;
    let bounds = Rect::new(Point::ORIGIN, Point { x: side, y: side })?;
    let child = Arc::new(Scene::blank(bounds));
    let mut page = Scene::blank(bounds);
    for id in [1, 2] {
        page.root.children.push(Node::Subscene(Subscene {
            id: NodeId(id),
            layer: LayerId(0),
            origin: OpaqueOrigin(vec![]),
            transform: Transform::IDENTITY,
            clip: None,
            scene: Arc::clone(&child),
        }));
    }
    composition.borrow_mut().page = Some(page);
    Ok(())
}

#[when("the page is validated")]
fn check(composition: &RefCell<Composition>) {
    let mut state = composition.borrow_mut();
    state.result = state.page.as_ref().map(Scene::validate);
}

#[when("the page is exchanged as a scene document")]
fn exchange(composition: &RefCell<Composition>) -> Result<(), Box<dyn std::error::Error>> {
    use cabochon_lapidary::SceneDocument;
    let mut state = composition.borrow_mut();
    let page = state.page.as_ref().ok_or("missing parent page")?;
    let encoded = SceneDocument::encode(page)?;
    let imported = SceneDocument::decode(&encoded)?;
    pretty_assertions::assert_eq!(&imported, page, "placement changed");
    state.page = Some(imported);
    Ok(())
}

#[then("both placements may reuse the child root identifier")]
fn accepted(composition: &RefCell<Composition>) {
    assert_eq!(
        composition.borrow().result,
        Some(Ok(())),
        "independent namespace lost"
    );
}

#[then("duplicate placement identifiers are rejected")]
fn duplicate(composition: &RefCell<Composition>) {
    let mut state = composition.borrow_mut();
    let result = state.page.as_mut().map(|page| {
        page.root.children.extend_from_within(..1);
        page.validate()
    });
    assert_eq!(
        result,
        Some(Err(SceneError::DuplicateNode)),
        "placement collision accepted"
    );
}

#[scenario(path = "tests/features/scene.feature")]
fn reuse(composition: RefCell<Composition>) {}
