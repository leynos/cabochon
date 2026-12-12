//! Attach marked content in the same order as the accessible scene tree.

use std::{collections::BTreeMap, num::NonZeroU16};

use cabochon_lapidary::{
    AccessibilityNode,
    Content,
    ResolvedItem,
    scene::{NodeId, SemanticRole},
};
use krilla::{
    surface::Surface,
    tagging::{Artifact, ArtifactType, ContentTag, Identifier, SpanTag, Tag, TagGroup, TagTree},
};

/// An unannotated decoration stays outside the logical tree.
#[derive(Default)]
pub(super) struct Tags(BTreeMap<Vec<NodeId>, Option<Identifier>>);

impl Tags {
    /// Index leaf and group annotations before issuing drawing commands.
    pub(super) fn index(&mut self, nodes: &[AccessibilityNode]) {
        for node in nodes {
            self.0.insert(node.path.nodes.clone(), None);
            self.index(&node.children);
        }
    }

    /// Supply logical text once per run, including ligatures and RTL clusters.
    pub(super) fn start(&mut self, s: &mut Surface<'_>, item: &ResolvedItem) {
        let Some(slot) = self.0.get_mut(&item.path.nodes) else {
            s.start_tagged(ContentTag::Artifact(Artifact::with_kind(
                ArtifactType::Layout,
            )));
            return;
        };
        let tag = match &item.content {
            Content::Text(node, _) => ContentTag::Span(
                SpanTag::empty()
                    .with_lang(Some(&node.run.language.0))
                    .with_actual_text(Some(&node.run.text)),
            ),
            _ => ContentTag::Other,
        };
        *slot = Some(s.start_tagged(tag));
    }

    /// Preserve grouping even for accessible nodes without painted content.
    fn group(&mut self, node: &AccessibilityNode) -> TagGroup {
        let label = Some(node.annotation.label.clone());
        let mut group = match node.annotation.role {
            SemanticRole::Group => TagGroup::new(Tag::Div.with_alt_text(label)),
            SemanticRole::Heading => TagGroup::new(Tag::Hn(NonZeroU16::MIN, label)),
            SemanticRole::Text => TagGroup::new(Tag::Span.with_alt_text(label)),
            SemanticRole::Figure => TagGroup::new(Tag::Figure(label)),
            SemanticRole::Link => TagGroup::new(Tag::Link.with_alt_text(label)),
        };
        if let Some(Some(id)) = self.0.remove(&node.path.nodes) {
            group.push(id);
        }
        for child in &node.children {
            group.push(self.group(child));
        }
        group
    }

    /// Link the marked identifiers back to the structure tree.
    pub(super) fn finish(mut self, nodes: &[AccessibilityNode]) -> TagTree {
        let mut tree = TagTree::new();
        for node in nodes {
            tree.push(self.group(node));
        }
        tree
    }
}
