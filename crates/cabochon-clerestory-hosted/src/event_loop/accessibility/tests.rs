//! Read a real AccessKit update back through the independent consumer.
use accesskit_consumer::Tree;
use cabochon_clerestory::Element;
use cabochon_lapidary::{Point, Rect, Scale120};
use pretty_assertions::assert_eq;
use rstest::rstest;

use super::*;

#[rstest]
fn routes_follow_the_enabled_control() -> Result<(), Box<dyn std::error::Error>> {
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
    let mut button = AccessibleNode {
        role: Source::Button,
        name: "Save".into(),
        value: None,
        bounds,
        action: Some(Input::Activate(element.clone())),
        enabled: true,
        focused: true,
        children: vec![],
    };
    let mut root = AccessibleNode {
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
    let foreign = ActionRequest {
        action: Action::Click,
        target_tree: TreeId(accesskit::Uuid::from_bytes([1; 16])),
        target_node,
        data: None,
    };
    assert_eq!(routes.input(&foreign), None, "accepted another window tree");
    let tree = Tree::new(update, true);
    let focus = tree.state().focus().ok_or("lost focus")?;
    assert_eq!(focus.role(), Role::Button, "incorrect role");
    assert_eq!(
        focus.label().as_deref(),
        Some("Save"),
        "missing localized name"
    );
    let request = |action| ActionRequest {
        target_node,
        target_tree: TreeId::ROOT,
        action,
        data: None,
    };
    assert_eq!(
        routes.input(&request(Action::Click)),
        button.action,
        "missing activation"
    );
    assert_eq!(
        routes.input(&request(Action::Focus)),
        Some(Input::Focus(element)),
        "focus activated command"
    );
    assert_eq!(
        routes.input(&request(Action::Blur)),
        None,
        "unknown action accepted"
    );
    button.enabled = false;
    button.focused = false;
    root.children = vec![button];
    let disabled = Tree::new(routes.update(&root, mapping), true);
    assert_eq!(
        disabled.state().focus_in_tree().role(),
        Role::Window,
        "disabled focus"
    );
    assert_eq!(
        routes.input(&request(Action::Click)),
        None,
        "stale activation"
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
