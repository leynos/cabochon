//! Round-trip the generated scene space through the exchange format.

use cabochon_lapidary::{SceneDocument, scene::*};
use proptest::prelude::*;

use super::{scene::scenes, tally::check};

/// Visit every node on every page, including the embedded roots.
fn walk<'a>(group: &'a Group, level: usize, visit: &mut impl FnMut(&'a Node, usize)) {
    for child in &group.children {
        visit(child, level);
        match child {
            Node::Group(nested) => walk(nested, level + 1, visit),
            Node::Subscene(embedded) => walk(&embedded.scene.root, level + 1, visit),
            _ => {}
        }
    }
}

/// Name the classes that one node demonstrates.
fn classes(node: &Node) -> Vec<&'static str> {
    match node {
        Node::Group(group) if group.clip.is_some() => vec!["group", "clipped group"],
        Node::Group(_) => vec!["group"],
        Node::Shape(shape) => {
            let curved = |s: &Segment| matches!(s, Segment::Quadratic(..) | Segment::Cubic(..));
            if shape.path.segments.iter().any(curved) {
                vec!["shape", "curve"]
            } else {
                vec!["shape"]
            }
        }
        Node::Text(text) if text.run.direction == TextDirection::Rtl => vec!["right-to-left"],
        Node::Text(_) => vec!["left-to-right"],
        Node::Image(_) => vec!["image"],
        Node::HitRegion(_) => vec!["hit region"],
        Node::Subscene(_) => vec!["embedded"],
    }
}

#[test]
fn generated_scenes_survive_exchange() {
    let minimums = [
        ("group", 25),
        ("clipped group", 15),
        ("shape", 40),
        ("curve", 20),
        ("right-to-left", 25),
        ("left-to-right", 25),
        ("image", 20),
        ("hit region", 50),
        ("embedded", 25),
        ("four levels", 5),
        ("screen", 20),
        ("document", 20),
        ("print", 20),
        ("perceptual", 25),
        ("relative", 25),
    ];
    check(&scenes(), &minimums, |tally, scene| {
        let mut reached = Vec::new();
        let mut deepest = 0;
        walk(&scene.root, 1, &mut |node, level| {
            reached.extend(classes(node));
            deepest = deepest.max(level);
        });
        reached.push(match scene.output_intent {
            OutputIntent::Screen => "screen",
            OutputIntent::Document => "document",
            OutputIntent::Print(_) => "print",
        });
        reached.push(match scene.colour_intent {
            ColourIntent::Perceptual => "perceptual",
            ColourIntent::RelativeColorimetric => "relative",
        });
        if deepest >= 4 {
            reached.push("four levels");
        }
        for (class, _) in minimums {
            tally.note(class, reached.contains(&class));
        }
        prop_assert_eq!(scene.validate(), Ok(()), "generated scene must be valid");
        let encoded = SceneDocument::encode(&scene)
            .map_err(|error| TestCaseError::fail(format!("encode: {error}")))?;
        prop_assert_eq!(
            SceneDocument::decode(&encoded),
            Ok(scene),
            "scene changed during exchange"
        );
        Ok(())
    })
    .expect("exchange property");
}
