//! Interpret a scene recursively with whole-number matrices.
//!
//! The reference shares no code with the resolver. It relies on the integral
//! matrices that the generator supplies, so every mapped vertex is exact.

use cabochon_lapidary::{NodePath, Point, Rect, Transform, scene::*};

use super::{
    plane::{
        Extent,
        Matrix,
        contours,
        corners,
        extent,
        hull,
        point,
        shape_bounds,
        text_bounds,
        union,
    },
    scanline::winding,
};

/// Restrictions inherited by one operation.
#[derive(Clone, Debug)]
pub(crate) struct Crop {
    /// Outer page.
    media: Rect,
    /// Mapped ancestor rectangles, in outer-to-inner order.
    quads: Vec<Vec<Point>>,
}

impl Crop {
    /// Test every restriction without the production winding kernel.
    pub(crate) fn contains(&self, p: Point) -> bool {
        self.media.contains(p) && self.quads.iter().all(|quad| winding(quad, p) != 0)
    }
}

/// Expected paint operation.
pub(crate) struct Item {
    /// Placement identity.
    pub(crate) path: NodePath,
    /// Inherited print policy.
    pub(crate) printable: bool,
    /// Composed placement.
    pub(crate) matrix: Matrix,
    /// Inherited restrictions.
    pub(crate) crop: Crop,
    /// Ink extent before clipping.
    pub(crate) bounds: Option<Extent>,
}

/// Expected interaction target.
pub(crate) struct Hit {
    /// Placement identity.
    pub(crate) path: NodePath,
    /// Author token.
    pub(crate) region: HitRegionId,
    /// Inherited restrictions.
    pub(crate) crop: Crop,
    /// Mapped contours.
    contours: Vec<Vec<Point>>,
    /// Interior classification.
    rule: FillRule,
}

impl Hit {
    /// Classify the summed winding without regard to the clip.
    pub(crate) fn encloses(&self, p: Point) -> bool {
        let total: i64 = self.contours.iter().map(|path| winding(path, p)).sum();
        match self.rule {
            FillRule::NonZero => total != 0,
            FillRule::EvenOdd => total.rem_euclid(2) == 1,
        }
    }
}

/// Expected accessible object.
#[derive(Debug, Eq, PartialEq)]
pub(crate) struct Object {
    /// Placement identity.
    pub(crate) path: NodePath,
    /// Name and role.
    pub(crate) annotation: Annotation,
    /// Ink extent.
    pub(crate) bounds: Option<Extent>,
    /// Nearest accessible descendants.
    pub(crate) children: Vec<Self>,
}

/// Expected group range.
#[derive(Debug, Eq, PartialEq)]
pub(crate) struct Span {
    /// Placement identity.
    pub(crate) path: NodePath,
    /// Contiguous paint operations.
    pub(crate) items: std::ops::Range<usize>,
    /// Union of the descendants.
    pub(crate) bounds: Option<Extent>,
}

/// Complete interpretation of a scene.
#[derive(Default)]
pub(crate) struct Expected {
    /// Back-to-front operations.
    pub(crate) items: Vec<Item>,
    /// Back-to-front targets.
    pub(crate) hits: Vec<Hit>,
    /// Groups in opening order.
    pub(crate) groups: Vec<Span>,
    /// Accessible objects outside any annotated group.
    pub(crate) objects: Vec<Object>,
}

/// Inherited state, copied for each child.
#[derive(Clone)]
struct State<'a> {
    /// Page that supplies the layers.
    scene: &'a Scene,
    /// Select by the outer page's print policy instead of visibility.
    print: bool,
    /// Enclosing identity.
    path: NodePath,
    /// Inherited print policy.
    printable: bool,
    /// Enclosing placement.
    matrix: Matrix,
    /// Enclosing restrictions.
    crop: Crop,
}

impl State<'_> {
    /// Drop inactive nodes and inherit exclusion from print.
    fn select(&self, id: LayerId) -> Option<Self> {
        let layer = self.scene.layers.iter().find(|layer| layer.id == id)?;
        let active = if self.print {
            layer.printable
        } else {
            layer.visible
        };
        active.then(|| Self {
            printable: self.printable && layer.printable,
            ..self.clone()
        })
    }

    /// Extend the identity for a leaf.
    fn child(&self, id: NodeId) -> NodePath {
        let mut path = self.path.clone();
        path.nodes.push(id);
        path
    }

    /// Enter a nested coordinate system.
    fn enter(&self, id: NodeId, map: Transform, crop: Option<Rect>) -> Option<Self> {
        let mut next = self.clone();
        next.path = self.child(id);
        next.matrix = self.matrix.place(&Matrix::read(map));
        if let Some(rect) = crop {
            next.restrict(rect)?;
        }
        Some(next)
    }

    /// Intersect with a rectangle in the current coordinates.
    fn restrict(&mut self, rect: Rect) -> Option<()> {
        let quad: Option<Vec<_>> = corners(extent(rect))
            .into_iter()
            .map(|corner| point(self.matrix.map(corner)))
            .collect();
        self.crop.quads.push(quad?);
        Some(())
    }
}

/// Interpret a whole scene, or `None` if a coordinate leaves the domain.
pub(crate) fn interpret(scene: &Scene) -> Option<Expected> {
    let mut expected = Expected::default();
    let state = State {
        scene,
        print: matches!(scene.output_intent, OutputIntent::Print(_)),
        path: NodePath::default(),
        printable: true,
        matrix: Matrix::read(Transform::IDENTITY),
        crop: Crop {
            media: scene.page.media,
            quads: Vec::new(),
        },
    };
    let mut objects = Vec::new();
    expected.page(&state, &mut objects)?;
    expected.objects = objects;
    Some(expected)
}

impl Expected {
    /// Apply one page's layers and start its namespace at the root.
    fn page(&mut self, state: &State<'_>, objects: &mut Vec<Object>) -> Option<()> {
        let root = &state.scene.root;
        if let Some(entered) = state.select(root.layer) {
            self.group(root, &entered, objects)?;
        }
        Some(())
    }

    /// Collect the descendants, then summarize them.
    fn group(
        &mut self,
        group: &Group,
        parent: &State<'_>,
        objects: &mut Vec<Object>,
    ) -> Option<()> {
        let state = parent.enter(group.id, group.transform, group.clip)?;
        let (start, slot) = (self.items.len(), self.groups.len());
        let mut children = Vec::new();
        self.groups.push(Span {
            path: state.path.clone(),
            items: start..start,
            bounds: None,
        });
        for node in &group.children {
            if let Some(selected) = state.select(node_layer(node)) {
                self.node(node, &selected, &mut children)?;
            }
        }
        let bounds = self
            .items
            .iter()
            .skip(start)
            .fold(None, |total, item| union(total, item.bounds));
        let span = self.groups.get_mut(slot)?;
        span.items.end = self.items.len();
        span.bounds = bounds;
        match &group.annotation {
            Some(annotation) => objects.push(Object {
                path: state.path,
                annotation: annotation.clone(),
                bounds,
                children,
            }),
            None => objects.append(&mut children),
        }
        Some(())
    }

    /// Interpret one selected node.
    fn node(&mut self, node: &Node, state: &State<'_>, objects: &mut Vec<Object>) -> Option<()> {
        match node {
            Node::Group(group) => self.group(group, state, objects)?,
            Node::Subscene(child) => {
                let mut entered = state.enter(child.id, child.transform, child.clip)?;
                entered.path.origins.push(child.origin.clone());
                entered.restrict(child.scene.page.media)?;
                entered.scene = &child.scene;
                self.page(&entered, objects)?;
            }
            Node::Shape(shape) => self.paint(shape.id, state, shape_bounds(shape, &state.matrix)),
            Node::Image(image) => {
                let bounds = hull(corners(extent(image.bounds)).map(|p| state.matrix.map(p)));
                self.paint(image.id, state, bounds);
            }
            Node::Text(text) => {
                let bounds = text_bounds(text, &state.matrix);
                self.paint(text.id, state, bounds);
                objects.push(Object {
                    path: state.child(text.id),
                    annotation: text.annotation.clone().unwrap_or_else(|| Annotation {
                        role: SemanticRole::Text,
                        label: text.run.text.clone(),
                    }),
                    bounds,
                    children: Vec::new(),
                });
            }
            Node::HitRegion(hit) => self.hits.push(Hit {
                path: state.child(hit.id),
                region: hit.region,
                crop: state.crop.clone(),
                contours: contours(&hit.path, &state.matrix)?,
                rule: hit.path.rule,
            }),
        }
        Some(())
    }

    /// Append one paint operation.
    fn paint(&mut self, id: NodeId, state: &State<'_>, bounds: Option<Extent>) {
        self.items.push(Item {
            path: state.child(id),
            printable: state.printable,
            matrix: state.matrix,
            crop: state.crop.clone(),
            bounds,
        });
    }
}

/// Visibility policy of any node kind.
const fn node_layer(node: &Node) -> LayerId {
    match node {
        Node::Group(inner) => inner.layer,
        Node::Subscene(inner) => inner.layer,
        Node::Shape(inner) => inner.layer,
        Node::Image(inner) => inner.layer,
        Node::Text(inner) => inner.layer,
        Node::HitRegion(inner) => inner.layer,
    }
}
