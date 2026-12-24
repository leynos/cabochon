//! Validate local namespaces while charging each expansion to one shared budget.

use std::collections::BTreeSet;

use super::{Group, LayerId, Node, NodeId, OutputIntent, Path, Scene, Segment};
use crate::{Emu, Fixed16, Rect, Transform};

/// Structural failures, independent of font availability and raster decoding.
#[derive(Clone, Copy, Debug, Eq, PartialEq, thiserror::Error)]
pub enum SceneError {
    /// Two items share an identity.
    #[error("duplicate node identifier")]
    DuplicateNode,
    /// Two visibility policies share an identity.
    #[error("duplicate layer identifier")]
    DuplicateLayer,
    /// Visibility policy unknown.
    #[error("missing layer")]
    MissingLayer,
    /// Raster key unknown.
    #[error("missing image")]
    MissingImage,
    /// Embedded label exceeds its byte limit.
    #[error("origin exceeds 64 bytes")]
    OriginTooLong,
    /// A mapping collapses an axis.
    #[error("singular transform")]
    SingularTransform,
    /// Nesting, element count or payload size exceeds the expansion budget.
    #[error("scene expansion limit exceeded")]
    LimitExceeded,
    /// Physical or pixel dimensions are invalid.
    #[error("invalid dimensions or page boxes")]
    InvalidDimensions,
    /// Drawing instruction without a current contour.
    #[error("expected a move before drawing")]
    InvalidPath,
}

/// Remaining work across the entire expanded tree, including repeated instances.
struct Budget {
    /// Nodes, layers, image declarations and path instructions.
    elements: usize,
    /// Encoded raster bytes and variable-length strings.
    bytes: usize,
}

/// Refuse the first overrun, including one byte over an exhausted allowance.
fn charge(remaining: &mut usize, count: usize) -> Result<(), SceneError> {
    *remaining = remaining
        .checked_sub(count)
        .ok_or(SceneError::LimitExceeded)?;
    Ok(())
}

/// Require nested print boxes. Coincident exclusive edges are valid.
fn encloses(outer: Rect, inner: Rect) -> bool {
    outer.contains(inner.min()) && inner.max().x <= outer.max().x && inner.max().y <= outer.max().y
}

/// Compare products separately so even extreme signed coefficients fit.
fn check_transform(matrix: Transform) -> Result<(), SceneError> {
    if matrix.is_singular() {
        return Err(SceneError::SingularTransform);
    }
    Ok(())
}

impl Scene {
    /// Check all references and dimensions before resolution or exchange.
    /// See [`Scene::blank`] for an example.
    ///
    /// # Returns
    ///
    /// `Ok(())` if the scene satisfies every structural rule.
    ///
    /// # Errors
    ///
    /// Returns the first [`SceneError`] in traversal order. The root counts
    /// towards the 16 group levels, including embedded roots. Expanded scenes
    /// may contain 65,536 elements and 16 MiB of strings, origins and raster data.
    pub fn validate(&self) -> Result<(), SceneError> {
        let mut budget = Budget {
            elements: 65_536,
            bytes: 16 * 1024 * 1024,
        };
        self.visit(&mut budget, 1)
    }

    /// Reset identity at each embedded root, keeping the caller's budget.
    fn visit(&self, budget: &mut Budget, depth: usize) -> Result<(), SceneError> {
        if let OutputIntent::Print(print) = self.output_intent {
            if !encloses(self.page.media, print.bleed) || !encloses(print.bleed, print.trim) {
                return Err(SceneError::InvalidDimensions);
            }
        }
        let layers = self.validate_layers(budget)?;
        self.validate_images(budget)?;
        Namespace {
            scene: self,
            layers,
            nodes: BTreeSet::new(),
            budget,
        }
        .group(&self.root, depth)
    }

    /// Establish the identifiers available to nodes on this page.
    fn validate_layers(&self, budget: &mut Budget) -> Result<BTreeSet<LayerId>, SceneError> {
        charge(&mut budget.elements, self.layers.len())?;
        let mut layers = BTreeSet::new();
        for layer in &self.layers {
            charge(&mut budget.bytes, layer.name.len())?;
            if !layers.insert(layer.id) {
                return Err(SceneError::DuplicateLayer);
            }
        }
        Ok(layers)
    }

    /// Charge stored bytes even for images on hidden layers.
    fn validate_images(&self, budget: &mut Budget) -> Result<(), SceneError> {
        charge(&mut budget.elements, self.images.len())?;
        for image in self.images.values() {
            charge(&mut budget.bytes, image.png.len())?;
            if image.pixels.contains(&0)
                || image.intrinsic.width.min(image.intrinsic.height) <= Emu::ZERO
            {
                return Err(SceneError::InvalidDimensions);
            }
        }
        Ok(())
    }
}

/// A page's identifiers live through sibling groups and stop at embeddings.
struct Namespace<'a> {
    /// Owner of image keys.
    scene: &'a Scene,
    /// Declared visibility policies.
    layers: BTreeSet<LayerId>,
    /// Identities already encountered.
    nodes: BTreeSet<NodeId>,
    /// Shared remaining expansion capacity.
    budget: &'a mut Budget,
}

impl Namespace<'_> {
    /// Reserve an identity, including those on hidden layers.
    fn register(&mut self, id: NodeId, layer: LayerId) -> Result<(), SceneError> {
        charge(&mut self.budget.elements, 1)?;
        if !self.nodes.insert(id) {
            return Err(SceneError::DuplicateNode);
        }
        if !self.layers.contains(&layer) {
            return Err(SceneError::MissingLayer);
        }
        Ok(())
    }

    /// Validate a local coordinate system and its ordered descendants.
    fn group(&mut self, group: &Group, depth: usize) -> Result<(), SceneError> {
        if depth > 16 {
            return Err(SceneError::LimitExceeded);
        }
        self.register(group.id, group.layer)?;
        check_transform(group.transform)?;
        if let Some(annotation) = &group.annotation {
            charge(&mut self.budget.bytes, annotation.label.len())?;
        }
        for child in &group.children {
            self.child(child, depth)?;
        }
        Ok(())
    }

    /// Check type-specific references and payloads before descending.
    fn child(&mut self, node: &Node, depth: usize) -> Result<(), SceneError> {
        match node {
            Node::Group(group) => self.group(group, depth + 1),
            Node::Subscene(sub) => self.embedding(sub, depth),
            Node::Image(image) => {
                self.register(image.id, image.layer)?;
                if !self.scene.images.contains_key(&image.image) {
                    return Err(SceneError::MissingImage);
                }
                Ok(())
            }
            Node::HitRegion(hit) => {
                self.register(hit.id, hit.layer)?;
                self.path(&hit.path)
            }
            Node::Text(text) => self.text(text),
            Node::Shape(shape) => self.shape(shape),
        }
    }

    /// Register the placement in this namespace before crossing into the child.
    fn embedding(&mut self, sub: &super::Subscene, depth: usize) -> Result<(), SceneError> {
        self.register(sub.id, sub.layer)?;
        check_transform(sub.transform)?;
        if sub.origin.0.len() > 64 {
            return Err(SceneError::OriginTooLong);
        }
        charge(&mut self.budget.bytes, sub.origin.0.len())?;
        sub.scene.visit(self.budget, depth + 1)
    }

    /// Account for every source string, including accessible overrides.
    fn text(&mut self, text: &super::TextNode) -> Result<(), SceneError> {
        self.register(text.id, text.layer)?;
        if text.run.font.size <= Emu::ZERO {
            return Err(SceneError::InvalidDimensions);
        }
        if let Some(annotation) = &text.annotation {
            charge(&mut self.budget.bytes, annotation.label.len())?;
        }
        for value in [&text.run.text, &text.run.font.family, &text.run.language.0] {
            charge(&mut self.budget.bytes, value.len())?;
        }
        Ok(())
    }

    /// Require a positive width and a mitre limit of at least one.
    fn shape(&mut self, shape: &super::Shape) -> Result<(), SceneError> {
        self.register(shape.id, shape.layer)?;
        if let Some(stroke) = shape.paint.stroke {
            if stroke.width <= Emu::ZERO || stroke.mitre_limit.to_bits() < Fixed16::ONE.to_bits() {
                return Err(SceneError::InvalidDimensions);
            }
        }
        self.path(&shape.path)
    }

    /// Closed contours must restart with an explicit move.
    fn path(&mut self, path: &Path) -> Result<(), SceneError> {
        charge(&mut self.budget.elements, path.segments.len())?;
        let mut active = false;
        for segment in &path.segments {
            match segment {
                Segment::Move(_) => active = true,
                _ if !active => return Err(SceneError::InvalidPath),
                Segment::Close => active = false,
                _ => {}
            }
        }
        Ok(())
    }
}
