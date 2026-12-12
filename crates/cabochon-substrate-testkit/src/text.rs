//! Deterministic single-direction geometry for retained scene tests.

use cabochon_lapidary::{
    CaretStop,
    Emu,
    FontData,
    FontKey,
    Point,
    Rect,
    ShapedGlyph,
    ShapedRun,
    TextLayout,
    TextLayoutError,
    scene::{TextDirection, TextRun},
};
use unicode_segmentation::UnicodeSegmentation;

/// One em per extended grapheme, with the entire cell above the baseline.
/// The synthetic face is for geometry comparisons only.
///
/// # Examples
///
/// ```
/// use cabochon_lapidary::{FontKey, TextLayout};
/// use cabochon_substrate_testkit::MonospaceTextLayout;
/// let layout = MonospaceTextLayout;
/// assert!(layout.font_data(FontKey(0)).is_some(), "missing test face");
/// ```
pub struct MonospaceTextLayout;

/// Bound the synthetic output independently of source bytes.
const MAX_GLYPHS: usize = 65_536;

/// A virtual face shared by every cell.
const FACE: FontKey = FontKey(0);

/// Check the physical position before adding a cell to the output.
fn position(index: usize, advance: Emu) -> Result<Point, TextLayoutError> {
    let count = i64::try_from(index).map_err(|_| TextLayoutError::OutOfRange)?;
    let distance = advance
        .to_emu()
        .checked_mul(count)
        .ok_or(TextLayoutError::OutOfRange)?;
    let x = Emu::from_emu(distance).map_err(|_| TextLayoutError::OutOfRange)?;
    Ok(Point { x, y: Emu::ZERO })
}

/// A reversed run starts at the logical end of each cluster.
fn shape(run: &TextRun, reverse: bool) -> Result<ShapedRun, TextLayoutError> {
    let size = run.font.size;
    let mut glyphs = Vec::new();
    let mut caret_stops = Vec::new();
    let mut boundaries = run.text.grapheme_indices(true);
    loop {
        let next = if reverse {
            boundaries.next_back()
        } else {
            boundaries.next()
        };
        let Some((start, cluster)) = next else { break };
        if glyphs.len() >= MAX_GLYPHS {
            return Err(TextLayoutError::OutOfRange);
        }
        let origin = position(glyphs.len(), size)?;
        let edge = if reverse {
            start + cluster.len()
        } else {
            start
        };
        let offset = u32::try_from(edge).map_err(|_| TextLayoutError::OutOfRange)?;
        caret_stops.push(CaretStop { offset, origin });
        let first = cluster
            .chars()
            .next()
            .ok_or(TextLayoutError::InvalidLayout)?;
        glyphs.push(ShapedGlyph {
            origin,
            font: FACE,
            glyph_id: u32::from(first),
            cluster: u32::try_from(start).map_err(|_| TextLayoutError::OutOfRange)?,
        });
    }
    let end = position(glyphs.len(), size)?;
    let last = if reverse { 0 } else { run.text.len() };
    caret_stops.push(CaretStop {
        origin: end,
        offset: u32::try_from(last).map_err(|_| TextLayoutError::OutOfRange)?,
    });
    let ink_bounds = ink(size, end)?;
    Ok(ShapedRun {
        glyphs,
        ink_bounds,
        caret_stops,
    })
}

/// Empty runs retain a caret but contribute no painted area.
fn ink(size: Emu, end: Point) -> Result<Option<Rect>, TextLayoutError> {
    if end == Point::ORIGIN {
        return Ok(None);
    }
    let top = Emu::from_emu(-size.to_emu()).map_err(|_| TextLayoutError::OutOfRange)?;
    Rect::new(
        Point {
            x: Emu::ZERO,
            y: top,
        },
        end,
    )
    .map(Some)
    .map_err(|_| TextLayoutError::InvalidLayout)
}

impl TextLayout for MonospaceTextLayout {
    fn layout(&self, run: &TextRun) -> Result<ShapedRun, TextLayoutError> {
        if run.font.size <= Emu::ZERO {
            return Err(TextLayoutError::InvalidLayout);
        }
        shape(run, run.direction == TextDirection::Rtl)
    }

    fn font_data(&self, key: FontKey) -> Option<FontData> {
        (key == FACE).then(|| FontData {
            bytes: std::sync::Arc::from(&b"synthetic"[..]),
            index: 0,
        })
    }
}
