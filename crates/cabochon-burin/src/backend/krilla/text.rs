//! A glyph receives its logical UTF-8 cluster and exact baseline location.

use std::collections::{BTreeMap, BTreeSet};

use cabochon_lapidary::{
    FontKey,
    ShapedRun,
    scene::{FillRule, TextNode},
};
use krilla::{
    geom::{Point, Transform},
    surface::Surface,
    text::{Font, GlyphId, KrillaGlyph},
};

use super::geometry::{fill, length};

/// Every glyph starts at the shared layout position, including combining marks.
pub(super) fn draw(
    s: &mut Surface<'_>,
    fonts: &BTreeMap<FontKey, Font>,
    node: &TextNode,
    run: &ShapedRun,
) -> Option<()> {
    let size = length(node.run.font.size)?;
    s.set_stroke(None);
    s.set_fill(Some(fill(node.run.colour, FillRule::NonZero)?));
    let offset = Transform::from_translate(length(node.origin.x)?, length(node.origin.y)?);
    let text = &node.run.text;
    let ends: BTreeSet<_> = run
        .glyphs
        .iter()
        .map(|g| g.cluster as usize)
        .chain([text.len()])
        .collect();
    for glyph in &run.glyphs {
        let start = glyph.cluster as usize;
        let end = *ends.range((start + 1)..).next()?;
        text.get(start..end)?;
        let face = fonts.get(&glyph.font)?;
        let pos = Point::from_xy(length(glyph.origin.x)?, length(glyph.origin.y)?);
        let painted = KrillaGlyph::new(
            GlyphId::new(glyph.glyph_id),
            0.,
            0.,
            0.,
            0.,
            start..end,
            None,
        );
        s.push_transform(&offset);
        s.draw_glyphs(pos, &[painted], face.clone(), text, size, false);
        s.pop();
    }
    Some(())
}
