//! Read a real AccessKit update back through the independent consumer.

#![cfg(test)]

use accesskit_consumer::Tree;
use cabochon_clerestory::Element;
use cabochon_lapidary::{Point, Rect, Scale120};
use pretty_assertions::assert_eq;
use rstest::{fixture, rstest};

use super::*;

/// Initial button semantics, consumer tree and the routes produced from them.
struct EnabledControl {
    mapping: DeviceMapping,
    root: AccessibleNode,
    button: AccessibleNode,
    tree: Tree,
    routes: Routes,
    target_node: NodeId,
    element: Element,
}

#[fixture]
fn enabled_control() -> Result<EnabledControl, Box<dyn std::error::Error>> {
    let mapping = DeviceMapping {
        origin: Point::ORIGIN,
        scale: Scale120::new(120).ok_or("scale")?,
    };
    let end = Point {
        x: 95250.into(),
        y: 19050.into(),
    };
    let bounds = Some(Rect::new(Point::ORIGIN, end)?);
    let element = Element::Body(0);
    let button = AccessibleNode {
        role: Source::Button,
        name: "Save".into(),
        value: None,
        bounds,
        action: Some(Input::Activate(element.clone())),
        enabled: true,
        focused: true,
        children: vec![],
    };
    let root = AccessibleNode {
        role: Source::Window,
        name: "Demo".into(),
        value: None,
        bounds,
        action: None,
        enabled: true,
        focused: false,
        children: vec![button.clone()],
    };
    let mut routes = Routes::default();
    let update = routes.update(&root, mapping);
    let target_node = update.focus;
    let tree = Tree::new(update, true);
    Ok(EnabledControl {
        mapping,
        root,
        button,
        tree,
        routes,
        target_node,
        element,
    })
}

/// Build a request for this fixture's current target in the root tree.
///
/// For example, `request(control, Action::Click)` targets the enabled button.
fn request(control: &EnabledControl, action: Action) -> ActionRequest {
    ActionRequest {
        action,
        target_tree: TreeId::ROOT,
        target_node: control.target_node,
        data: None,
    }
}

#[rstest]
fn rejects_requests_for_another_tree(
    #[from(enabled_control)] fixture: Result<EnabledControl, Box<dyn std::error::Error>>,
) -> Result<(), Box<dyn std::error::Error>> {
    let control = fixture?;
    let foreign = ActionRequest {
        target_tree: TreeId(accesskit::Uuid::from_bytes([1; 16])),
        ..request(&control, Action::Click)
    };
    assert_eq!(
        control.routes.input(&foreign),
        None,
        "accepted another window tree"
    );
    Ok(())
}

#[rstest]
fn publishes_the_button_role_and_name(
    #[from(enabled_control)] fixture: Result<EnabledControl, Box<dyn std::error::Error>>,
) -> Result<(), Box<dyn std::error::Error>> {
    let control = fixture?;
    let focus = control
        .tree
        .state()
        .focus()
        .ok_or("enabled button lost focus")?;
    assert_eq!(focus.role(), Role::Button, "incorrect accessible role");
    assert_eq!(
        focus.label().as_deref(),
        Some("Save"),
        "missing localized name"
    );
    Ok(())
}

#[rstest]
fn routes_click_and_focus_but_ignores_unknown_actions(
    #[from(enabled_control)] fixture: Result<EnabledControl, Box<dyn std::error::Error>>,
) -> Result<(), Box<dyn std::error::Error>> {
    let control = fixture?;
    assert_eq!(
        control.routes.input(&request(&control, Action::Click)),
        control.button.action,
        "missing activation"
    );
    assert_eq!(
        control.routes.input(&request(&control, Action::Focus)),
        Some(Input::Focus(control.element.clone())),
        "focus activated command"
    );
    assert_eq!(
        control.routes.input(&request(&control, Action::Blur)),
        None,
        "unknown action accepted"
    );
    Ok(())
}

#[rstest]
fn disabled_control_loses_focus_and_stale_activation(
    #[from(enabled_control)] fixture: Result<EnabledControl, Box<dyn std::error::Error>>,
) -> Result<(), Box<dyn std::error::Error>> {
    let EnabledControl {
        mapping,
        mut root,
        mut button,
        mut routes,
        target_node,
        ..
    } = fixture?;
    button.enabled = false;
    button.focused = false;
    root.children = vec![button];
    let disabled = Tree::new(routes.update(&root, mapping), true);
    let stale_activation = ActionRequest {
        action: Action::Click,
        target_tree: TreeId::ROOT,
        target_node,
        data: None,
    };
    assert_eq!(
        disabled.state().focus_in_tree().role(),
        Role::Window,
        "disabled control retained focus"
    );
    assert_eq!(
        routes.input(&stale_activation),
        None,
        "disabled control kept a stale activation route"
    );
    Ok(())
}

#[rstest]
fn separator_is_structural() {
    let node = AccessibleNode {
        role: Source::Separator,
        name: String::new(),
        bounds: None,
        value: None,
        action: None,
        focused: false,
        enabled: false,
        children: Vec::new(),
    };
    let mapping = DeviceMapping {
        origin: Point::ORIGIN,
        scale: Scale120::new(120).expect("scale"),
    };
    let update = Routes::default().update(&node, mapping);
    let root = update.nodes.first().expect("root");
    assert_eq!(root.1.role(), Role::Splitter, "separator role");
    assert_eq!(
        root.1.is_hidden(),
        false,
        "semantic divider treated as collapsed command"
    );
}
