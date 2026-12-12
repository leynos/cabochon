//! Project visual runs into baseline-relative physical coordinates.

use std::collections::BTreeMap;

use cabochon_lapidary::{
    CaretStop,
    Emu,
    FontKey,
    Point,
    Rect,
    ShapedGlyph,
    ShapedRun,
    TextLayoutError,
};
use parley::{Layout, Run};
use skrifa::{
    FontRef,
    GlyphId,
    MetadataProvider,
    instance::{LocationRef, Size},
    metrics::BoundingBox,
};

use crate::float_boundary::{advance, physical};

/// Both pens start at the visual left. A ligature may span several stops.
struct Positions {
    /// Em size in physical coordinates.
    size: Emu,
    /// Visual insertion point.
    pen: f64,
    /// Shared display list for text playback.
    result: ShapedRun,
}

impl Positions {
    /// Append a visual stop, coalescing adjacent cluster boundaries.
    fn stop(&mut self, offset: usize) -> Result<(), TextLayoutError> {
        let caret = CaretStop {
            offset: u32::try_from(offset).map_err(|_| TextLayoutError::OutOfRange)?,
            origin: Point {
                x: physical(self.pen, self.size)?,
                y: Emu::ZERO,
            },
        };
        if self.result.caret_stops.last() != Some(&caret) {
            self.result.caret_stops.push(caret);
        }
        Ok(())
    }

    /// Resolve one glyph offset against its visual pen.
    fn place(
        &self,
        cluster: (FontKey, usize),
        glyph: &parley::Glyph,
        pen: f64,
    ) -> Result<ShapedGlyph, TextLayoutError> {
        if glyph.id == 0 {
            return Err(TextLayoutError::NoFontCovers);
        }
        Ok(ShapedGlyph {
            font: cluster.0,
            glyph_id: glyph.id,
            cluster: u32::try_from(cluster.1).map_err(|_| TextLayoutError::OutOfRange)?,
            origin: Point {
                x: physical(advance(pen, glyph.x), self.size)?,
                y: physical(f64::from(glyph.y), self.size)?,
            },
        })
    }

    /// Glyph order and insertion order can differ within an Arabic ligature.
    fn append(&mut self, run: &Run<'_, ()>, font: FontKey) -> Result<(), TextLayoutError> {
        let face =
            FontRef::new(run.font().data.data()).map_err(|_| TextLayoutError::InvalidLayout)?;
        let metrics =
            face.glyph_metrics(Size::new(crate::float_boundary::EM), LocationRef::default());
        let mut glyph_pen = self.pen;
        for cluster in run.visual_clusters() {
            let range = cluster.text_range();
            let (left, right) = if run.is_rtl() {
                (range.end, range.start)
            } else {
                (range.start, range.end)
            };
            self.stop(left)?;
            for glyph in cluster.glyphs() {
                let placed = self.place((font, range.start), &glyph, glyph_pen)?;
                let bounds = metrics
                    .bounds(GlyphId::new(glyph.id))
                    .ok_or(TextLayoutError::InvalidLayout)?;
                self.include(placed.origin, bounds)?;
                self.result.glyphs.push(placed);
                glyph_pen = advance(glyph_pen, glyph.advance);
            }
            self.pen = advance(self.pen, cluster.advance());
            self.stop(right)?;
        }
        Ok(())
    }

    /// Font outlines use an upward y axis. Expand by one EMU for rounding.
    fn include(&mut self, origin: Point, bounds: BoundingBox) -> Result<(), TextLayoutError> {
        if bounds.x_min >= bounds.x_max || bounds.y_min >= bounds.y_max {
            return Ok(());
        }
        let axis = |start: Emu, offset: f32, sign: i64, pad: i64| {
            let delta = physical(f64::from(offset), self.size)?;
            Emu::from_emu(start.to_emu() + sign * delta.to_emu() + pad)
                .map_err(|_| TextLayoutError::OutOfRange)
        };
        let mut min = Point {
            x: axis(origin.x, bounds.x_min, 1, -1)?,
            y: axis(origin.y, bounds.y_max, -1, -1)?,
        };
        let mut max = Point {
            x: axis(origin.x, bounds.x_max, 1, 1)?,
            y: axis(origin.y, bounds.y_min, -1, 1)?,
        };
        if let Some(prior) = self.result.ink_bounds {
            min.x = min.x.min(prior.min().x);
            min.y = min.y.min(prior.min().y);
            max.x = max.x.max(prior.max().x);
            max.y = max.y.max(prior.max().y);
        }
        self.result.ink_bounds =
            Some(Rect::new(min, max).map_err(|_| TextLayoutError::OutOfRange)?);
        Ok(())
    }
}

/// Convert a single line without constructing a second shaping context.
pub(super) fn shape(
    layout: &Layout<()>,
    size: Emu,
    keys: &BTreeMap<u64, FontKey>,
) -> Result<ShapedRun, TextLayoutError> {
    let mut positions = Positions {
        size,
        pen: 0.0,
        result: ShapedRun {
            glyphs: vec![],
            caret_stops: vec![],
            ink_bounds: None,
        },
    };
    for line in layout.lines() {
        for run in line.runs() {
            let font = keys
                .get(&run.font().data.id())
                .ok_or(TextLayoutError::NoFontCovers)?;
            positions.append(&run, *font)?;
        }
    }
    if positions.result.caret_stops.is_empty() {
        positions.stop(0)?;
    }
    Ok(positions.result)
}
