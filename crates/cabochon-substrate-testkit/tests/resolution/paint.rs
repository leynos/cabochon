//! Check retained paint, font identity, group spans and invalidation.

use cabochon_lapidary::{
    Content,
    FontData,
    FontKey,
    ShapedRun,
    TextLayout,
    TextLayoutError,
    scene::{
        Colour,
        ColourIntent,
        FontRequest,
        ImageId,
        ImageNode,
        ImageResource,
        LanguageTag,
        LineCap,
        LineJoin,
        OutputIntent,
        Paint,
        PrintIntent,
        Shape,
        Size,
        Stroke,
        TextDirection,
        TextNode,
        TextRun,
    },
};
use pretty_assertions::assert_eq;
use proptest::prelude::*;
use rstest::rstest;

use super::{
    Annotation,
    Arc,
    FillRule,
    Fixed16,
    Group,
    LayerId,
    MonospaceTextLayout,
    Node,
    NodeId,
    Path,
    Point,
    Scene,
    Segment,
    SemanticRole,
    damage,
    harness,
    page,
    point,
    resolve,
};

/// Shared fixture paint.
const INK: Colour = Colour {
    red: 0,
    green: 0,
    blue: 0,
    alpha: u16::MAX,
};

/// A short label above a non-zero baseline.
pub(super) fn label(id: u32, text: &str) -> Node {
    Node::Text(TextNode {
        id: NodeId(id),
        layer: LayerId(0),
        origin: point(10, 20),
        annotation: None,
        run: TextRun {
            text: text.into(),
            font: FontRequest {
                family: "test".into(),
                size: point(10, 0).x,
            },
            direction: TextDirection::Ltr,
            language: LanguageTag("en".into()),
            colour: INK,
        },
    })
}

/// Rebind a retained key to different bytes.
struct Replacement;
impl TextLayout for Replacement {
    fn layout(&self, run: &TextRun) -> Result<ShapedRun, TextLayoutError> {
        MonospaceTextLayout.layout(run)
    }
    fn font_data(&self, _key: FontKey) -> Option<FontData> {
        Some(FontData {
            bytes: Arc::from([42]),
            index: 0,
        })
    }
}

#[rstest]
fn text_damage(#[from(page)] fixture_page: Result<Scene, cabochon_lapidary::GeometryOutOfRange>) {
    let mut page = fixture_page.expect("fixture page");
    let empty = harness(&page).expect("resolve fixture");
    page.root.children.push(label(1, "ab"));
    let painted = harness(&page).expect("resolve fixture");
    let item = painted.items().first().expect("label");
    let area = item.bounds.expect("ink");
    assert_eq!(area.min(), point(10, 10), "baseline");
    assert_eq!(area.max(), point(30, 20), "extent");
    assert_eq!(painted.fonts().len(), 1, "missing face");
    assert_eq!(
        damage(&empty, &painted).regions,
        vec![area],
        "first insertion"
    );
    assert_eq!(damage(&painted, &empty).regions, vec![area], "removal");
    assert!(
        damage(&painted, &painted).regions.is_empty(),
        "unchanged scene"
    );
    let replaced = resolve(&page, &Replacement).expect("new face");
    assert!(
        damage(&painted, &replaced)
            .regions
            .contains(&painted.media()),
        "replacement font skipped"
    );
}

#[rstest]
fn accessible_groups(
    #[from(page)] fixture_page: Result<Scene, cabochon_lapidary::GeometryOutOfRange>,
) {
    let mut page = fixture_page.expect("fixture page");
    page.root.annotation = Some(Annotation {
        role: SemanticRole::Group,
        label: "Panel".into(),
    });
    let mut group = Group::new(NodeId(1), LayerId(0));
    group.transform.tx = point(20, 0).x;
    let mut title = label(2, "title");
    if let Node::Text(run) = &mut title {
        run.annotation = Some(Annotation {
            role: SemanticRole::Heading,
            label: "Summary".into(),
        });
    }
    group.children.push(title);
    page.root.children = vec![Node::Group(group), label(3, "body"), label(4, "")];
    let result = harness(&page).expect("resolve fixture");
    let root = result.accessibility_nodes().first().expect("panel");
    let span = result.groups().first().expect("root");
    assert_eq!(span.items, 0..3, "paint range");
    assert_eq!(span.bounds, root.bounds, "group extent");
    assert_eq!(
        root.bounds.expect("panel bounds").max(),
        point(80, 20),
        "descendant union"
    );
    assert_eq!(root.children.len(), 3, "missing label");
    let summary: Vec<_> = root
        .children
        .iter()
        .map(|n| {
            format!(
                "{:?} {} {:?}",
                n.annotation.role,
                n.annotation.label,
                n.bounds.map(|r| r.min().x.to_emu())
            )
        })
        .collect();
    insta::assert_debug_snapshot!(summary,@r#"
    [
        "Heading Summary Some(30)",
        "Text body Some(10)",
        "Text  None",
    ]
    "#);
}

#[rstest]
fn stroke_margin(#[from(page)] fixture_page: Result<Scene, cabochon_lapidary::GeometryOutOfRange>) {
    let mut page = fixture_page.expect("fixture page");
    let stroke = Stroke {
        width: point(10, 0).x,
        colour: INK,
        cap: LineCap::Square,
        join: LineJoin::Mitre,
        mitre_limit: Fixed16::from_bits(4 * 65536),
    };
    page.root.children.push(Node::Shape(Shape {
        id: NodeId(1),
        layer: LayerId(0),
        paint: Paint {
            fill: None,
            stroke: Some(stroke),
        },
        path: Path {
            rule: FillRule::NonZero,
            segments: vec![
                Segment::Move(Point::ORIGIN),
                Segment::Line(point(50, 20)),
                Segment::Quadratic(point(100, 120), point(60, 40)),
                Segment::Cubic(point(-25, 10), point(20, 50), point(0, 10)),
                Segment::Close,
            ],
        },
    }));
    let snapshot = harness(&page).expect("resolve fixture");
    let extent = snapshot
        .items()
        .first()
        .expect("shape")
        .bounds
        .expect("extent");
    assert_eq!(extent.min(), point(-45, -20), "mitre clearance");
    assert_eq!(
        extent.max(),
        point(121, 141),
        "control hull and exclusive edge"
    );
}

#[rstest]
fn resource_and_layer(
    #[from(page)] fixture_page: Result<Scene, cabochon_lapidary::GeometryOutOfRange>,
) {
    let mut page = fixture_page.expect("fixture page");
    let image = ImageId(1);
    page.images.insert(
        image,
        ImageResource {
            png: vec![42],
            digest: [0; 32],
            pixels: [1, 1],
            intrinsic: Size {
                width: point(1, 1).x,
                height: point(1, 1).y,
            },
        },
    );
    for id in [1, 2] {
        page.root.children.push(Node::Image(ImageNode {
            id: NodeId(id),
            layer: LayerId(0),
            image,
            bounds: page.page.media,
        }));
    }
    page.layers.first_mut().expect("layer").visible = false;
    let hidden = harness(&page).expect("resolve fixture");
    assert!(hidden.items().is_empty(), "hidden content retained");
    page.output_intent = OutputIntent::Print(PrintIntent {
        trim: page.page.media,
        bleed: page.page.media,
    });
    let print = harness(&page).expect("resolve fixture");
    assert_eq!(print.intent(), page.output_intent, "lost print intent");
    let resources: Vec<_> = print
        .items()
        .iter()
        .filter_map(|item| match &item.content {
            Content::Image(_, data) => Some(data),
            _ => None,
        })
        .collect();
    assert_eq!(resources.len(), 2, "missing print image");
    assert!(
        Arc::ptr_eq(
            resources.first().expect("first"),
            resources.last().expect("last")
        ),
        "duplicate image allocation"
    );
    assert!(
        damage(&hidden, &print).regions.contains(&page.page.media),
        "intent change"
    );
    page.colour_intent = ColourIntent::Perceptual;
    let changed = harness(&page).expect("resolve fixture");
    assert_eq!(changed.colour(), ColourIntent::Perceptual, "lost intent");
    assert!(
        damage(&print, &changed).regions.contains(&page.page.media),
        "colour change"
    );
}

proptest! {
    #[test]
    fn changing_middle(prefix in 0u32..5,suffix in 0u32..5,size in 1usize..16,remove in any::<bool>()){
        let mut scene=page().expect("fixture page");
        scene.root.children=(1..=prefix).map(|id|label(id,"a")).collect();
        scene.root.children.push(label(20,&"z".repeat(size)));
        scene.root.children.extend((30..30+suffix).map(|id|label(id,"b")));
        let old=harness(&scene).expect("resolve fixture");
        let index=prefix as usize;
        let old_area=old.items().get(index).and_then(|item|item.bounds).expect("old ink");
        scene.root.children.remove(index);
        if !remove {scene.root.children.insert(index,label(20,"xy"));}
        let new=harness(&scene).expect("resolve fixture");
        let regions=damage(&old,&new).regions;
        prop_assert_eq!(regions.first(),Some(&old_area),"lost changed middle");
        prop_assert_eq!(regions.len(),if remove{1}else{2},"unchanged siblings damaged");
    }
}

#[rstest]
fn scaled_ink_includes_last_cell(
    #[from(page)] fixture_page: Result<Scene, cabochon_lapidary::GeometryOutOfRange>,
) {
    let mut scene = fixture_page.expect("valid page");
    scene.root.transform.xx = Fixed16::from_bits(2 * 65_536);
    scene.root.transform.yy = Fixed16::from_bits(-2 * 65_536);
    scene.root.children.push(label(5, "a"));
    let snapshot = harness(&scene).expect("resolved text");
    let area = snapshot
        .items()
        .first()
        .expect("label")
        .bounds
        .expect("ink");
    assert_eq!(
        area.min(),
        point(20, -40),
        "negative scale clipped last row"
    );
    assert_eq!(
        area.max(),
        point(40, -20),
        "positive scale clipped last column"
    );
}

#[rstest]
fn print_exclusions_stop_at_the_end_of_a_group(
    #[from(page)] fixture_page: Result<Scene, cabochon_lapidary::GeometryOutOfRange>,
) {
    let mut scene = fixture_page.expect("fixture page");
    scene.layers.push(cabochon_lapidary::scene::LayerSpec {
        id: LayerId(1),
        name: "screen guides".into(),
        visible: true,
        printable: false,
    });
    let mut guides = Group::new(NodeId(1), LayerId(1));
    guides.children.push(label(2, "inside guide group"));
    let mut guide = label(3, "standalone guide");
    if let Node::Text(text) = &mut guide {
        text.layer = LayerId(1);
    }
    scene.root.children = vec![Node::Group(guides), guide, label(4, "body")];
    let screen = harness(&scene).expect("resolve visible labels");
    let policies: Vec<_> = screen.items().iter().map(|item| item.printable).collect();
    assert_eq!(
        policies,
        vec![false, false, true],
        "print exclusions must cover descendants and leave siblings unchanged"
    );
}
