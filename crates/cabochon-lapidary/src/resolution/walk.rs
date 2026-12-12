//! Resolve each subtree with its own inherited placement, clip and layer table.

use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

use super::{
    AccessibilityNode,
    Clip,
    Content,
    GroupSpan,
    HitPath,
    NodePath,
    ResolveError,
    ResolvedHit,
    ResolvedItem,
    ResolvedScene,
    bounds,
    hit,
};
use crate::{
    FontSet,
    Rect,
    TextLayout,
    Transform,
    scene::{
        Annotation,
        Group,
        ImageId,
        ImageResource,
        LayerId,
        Node,
        NodeId,
        OutputIntent,
        Scene,
        SceneError,
        SemanticRole,
        TextNode,
    },
};

/// Resolve a validated root. All budgets span every embedded instance.
pub(super) fn build(scene: &Scene, layout: &dyn TextLayout) -> Result<ResolvedScene, ResolveError> {
    let state = Placement {
        printable: true,
        path: NodePath::default(),
        map: Transform::IDENTITY,
        clip: Clip {
            page: scene.page.media,
            polygons: Vec::new(),
        },
    };
    let mut resolver = Resolver {
        output: ResolvedScene {
            media: scene.page.media,
            intent: scene.output_intent,
            colour: scene.colour_intent,
            items: Vec::new(),
            groups: Vec::new(),
            hits: Vec::new(),
            fonts: FontSet::new(),
            accessible: Vec::new(),
        },
        layout,
        vertices: 262_144,
        glyphs: 262_144,
    };
    resolver.page(scene, &state)?;
    Ok(resolver.output)
}

/// Inherited state for a single placement.
#[derive(Clone)]
struct Placement {
    /// Inherited print policy.
    printable: bool,
    /// Namespace of the current subtree.
    path: NodePath,
    /// Composed local-to-page transform.
    map: Transform,
    /// Accumulated ancestor restrictions.
    clip: Clip,
}

impl Placement {
    /// Extend the path before entering another coordinate system.
    fn enter(
        &self,
        id: NodeId,
        transform: Transform,
        crop: Option<Rect>,
    ) -> Result<Self, ResolveError> {
        let map = self.map.compose(transform)?;
        let mut clip = self.clip.clone();
        if let Some(rect) = crop {
            clip.restrict(map, rect)?;
        }
        Ok(Self {
            printable: self.printable,
            map,
            clip,
            path: self.path.child(id),
        })
    }

    /// Each paint item retains exactly the clip used by its siblings.
    fn item(&self, id: NodeId, content: Content, bounds: Option<Rect>) -> ResolvedItem {
        ResolvedItem {
            printable: self.printable,
            path: self.path.child(id),
            transform: self.map,
            clip: self.clip.clone(),
            bounds,
            content,
        }
    }
}

/// Reuse image data within the page namespace.
struct Page<'a> {
    /// Current local namespace.
    scene: &'a Scene,
    /// Layers selected for the root destination.
    active: BTreeSet<LayerId>,
    /// Visible layers excluded from paper.
    excluded: BTreeSet<LayerId>,
    /// Resource cache for this page instance.
    images: BTreeMap<ImageId, Arc<ImageResource>>,
}

impl Page<'_> {
    /// Load once on first visible use.
    fn image(&mut self, id: ImageId) -> Result<Arc<ImageResource>, ResolveError> {
        let source = self.scene.images.get(&id).ok_or(SceneError::MissingImage)?;
        Ok(Arc::clone(
            self.images
                .entry(id)
                .or_insert_with(|| Arc::new(source.clone())),
        ))
    }
}

/// A failed traversal discards the entire partial result.
struct Resolver<'a> {
    /// In-progress immutable snapshot.
    output: ResolvedScene,
    /// Session-local shaping service.
    layout: &'a dyn TextLayout,
    /// Remaining flattened vertex budget.
    vertices: usize,
    /// Remaining glyph budget.
    glyphs: usize,
}

impl Resolver<'_> {
    /// The root intent governs all embedded layer visibility.
    fn page(&mut self, scene: &Scene, state: &Placement) -> Result<(), ResolveError> {
        let print = matches!(self.output.intent, OutputIntent::Print(_));
        let active = scene
            .layers
            .iter()
            .filter(|l| if print { l.printable } else { l.visible })
            .map(|l| l.id)
            .collect();
        let mut page = Page {
            scene,
            active,
            excluded: scene
                .layers
                .iter()
                .filter(|l| !l.printable)
                .map(|l| l.id)
                .collect(),
            images: BTreeMap::new(),
        };
        if !page.active.contains(&scene.root.layer) {
            return Ok(());
        }
        self.group(&scene.root, state, &mut page)
    }

    /// Capture the start of both the paint and accessibility ranges.
    fn group(
        &mut self,
        group: &Group,
        parent: &Placement,
        page: &mut Page<'_>,
    ) -> Result<(), ResolveError> {
        let mut state = parent.enter(group.id, group.transform, group.clip)?;
        state.printable &= !page.excluded.contains(&group.layer);
        let start = self.output.items.len();
        let index = self.output.groups.len();
        let children = self.output.accessible.len();
        self.output.groups.push(GroupSpan {
            path: state.path.clone(),
            items: start..start,
            bounds: None,
        });
        for node in &group.children {
            self.visit(node, &state, page)?;
        }
        let mut extent = None;
        for item in self.output.items.iter().skip(start) {
            extent = bounds::union(extent, item.bounds)?;
        }
        let span = self
            .output
            .groups
            .get_mut(index)
            .ok_or(ResolveError::Limit)?;
        span.items.end = self.output.items.len();
        span.bounds = extent;
        if let Some(annotation) = &group.annotation {
            let nested = self.output.accessible.split_off(children);
            self.output.accessible.push(AccessibilityNode {
                path: state.path,
                annotation: annotation.clone(),
                bounds: extent,
                children: nested,
            });
        }
        Ok(())
    }

    /// Skip hidden leaves before any shaping or resource lookup.
    fn visit(
        &mut self,
        node: &Node,
        state: &Placement,
        page: &mut Page<'_>,
    ) -> Result<(), ResolveError> {
        if !page.active.contains(&node.layer()) {
            return Ok(());
        }
        let mut restricted;
        let placement = if state.printable && page.excluded.contains(&node.layer()) {
            restricted = state.clone();
            restricted.printable = false;
            &restricted
        } else {
            state
        };
        match node {
            Node::Group(group) => self.group(group, placement, page)?,
            Node::Subscene(child) => self.embed(child, placement)?,
            Node::Shape(shape) => self.shape(shape, placement)?,
            Node::Image(image) => self.image(image, placement, page)?,
            Node::Text(text) => self.text(text, placement)?,
            Node::HitRegion(region) => self.hit(region, placement)?,
        }
        Ok(())
    }

    /// Start a fresh namespace under the placement crop.
    fn embed(
        &mut self,
        child: &crate::scene::Subscene,
        state: &Placement,
    ) -> Result<(), ResolveError> {
        let mut placement = state.enter(child.id, child.transform, child.clip)?;
        placement.path.origins.push(child.origin.clone());
        placement
            .clip
            .restrict(placement.map, child.scene.page.media)?;
        self.page(&child.scene, &placement)?;
        Ok(())
    }

    /// Bound painted paths from the original controls.
    fn shape(
        &mut self,
        shape: &crate::scene::Shape,
        state: &Placement,
    ) -> Result<(), ResolveError> {
        let extent = bounds::shape(state.map, shape)?;
        self.output
            .items
            .push(state.item(shape.id, Content::Shape(shape.clone()), extent));
        Ok(())
    }

    /// Retain resource bytes for the destination rectangle.
    fn image(
        &mut self,
        image: &crate::scene::ImageNode,
        state: &Placement,
        page: &mut Page<'_>,
    ) -> Result<(), ResolveError> {
        let content = Content::Image(image.clone(), page.image(image.image)?);
        let extent = state.map.ink_bounds(image.bounds)?;
        self.output
            .items
            .push(state.item(image.id, content, Some(extent)));
        Ok(())
    }

    /// Resolve a target without creating a paint item.
    fn hit(
        &mut self,
        region: &crate::scene::HitRegion,
        state: &Placement,
    ) -> Result<(), ResolveError> {
        let target = HitPath {
            path: state.path.child(region.id),
            region: region.region,
        };
        let contours = hit::flatten(&region.path, state.map, &mut self.vertices)?;
        self.output.hits.push(ResolvedHit {
            target,
            clip: state.clip.clone(),
            contours,
        });
        Ok(())
    }

    /// Retain identical extents for paint and accessibility.
    fn text(&mut self, text: &TextNode, state: &Placement) -> Result<(), ResolveError> {
        let shaped = self.layout.layout(&text.run)?;
        self.glyphs = self
            .glyphs
            .checked_sub(shaped.glyphs.len())
            .ok_or(ResolveError::Limit)?;
        shaped.retain_fonts(&text.run.text, self.layout, &mut self.output.fonts)?;
        let extent = bounds::text(state.map, text.origin, shaped.ink_bounds)?;
        let item = state.item(text.id, Content::Text(text.clone(), shaped), extent);
        let annotation = text.annotation.clone().unwrap_or_else(|| Annotation {
            role: SemanticRole::Text,
            label: text.run.text.clone(),
        });
        self.output.accessible.push(AccessibilityNode {
            path: item.path.clone(),
            annotation,
            bounds: extent,
            children: Vec::new(),
        });
        self.output.items.push(item);
        Ok(())
    }
}
