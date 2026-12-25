//! Baseline-relative glyph positions shared by every output adapter.

use std::{collections::BTreeMap, sync::Arc};

use crate::{Point, Rect, scene::TextRun};

/// Face identity local to one layout session.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct FontKey(pub u32);

/// Immutable face bytes with a zero-based collection index.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FontData {
    /// Source font or collection.
    pub bytes: Arc<[u8]>,
    /// Face inside that collection.
    pub index: u32,
}

/// Faces used by the shaped glyphs in one scene.
pub type FontSet = BTreeMap<FontKey, FontData>;

/// One positioned glyph in visual order.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ShapedGlyph {
    /// Selected face, possibly a fallback.
    pub font: FontKey,
    /// Face-specific glyph identifier.
    pub glyph_id: u32,
    /// UTF-8 byte offset of the source cluster.
    pub cluster: u32,
    /// Baseline-relative position in physical units.
    pub origin: Point,
}

/// Insertion point at a grapheme boundary.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CaretStop {
    /// UTF-8 byte offset, including the end of the run.
    pub offset: u32,
    /// Position relative to the run's baseline origin.
    pub origin: Point,
}

/// Reusable physical layout. Backends must not reshape this text.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ShapedRun {
    /// Positioned glyphs, each with its selected face.
    pub glyphs: Vec<ShapedGlyph>,
    /// Conservative extent, absent for a run without ink.
    pub ink_bounds: Option<Rect>,
    /// Visually ordered insertion positions.
    pub caret_stops: Vec<CaretStop>,
}

/// Explicit rejection at the text adapter boundary.
#[derive(Clone, Copy, Debug, Eq, PartialEq, thiserror::Error)]
pub enum TextLayoutError {
    /// No available face covers the requested cluster.
    #[error("no font covers the requested text")]
    NoFontCovers,
    /// A selected face could not be retained.
    #[error("missing glyph face")]
    MissingFont(FontKey),
    /// An adapter supplied invalid source offsets or omitted caret stops.
    #[error("inconsistent text layout")]
    InvalidLayout,
    /// Physical or storage bounds exceeded.
    #[error("text exceeds the layout range")]
    OutOfRange,
}

/// Boundary between scene resolution and platform-independent shaping.
/// For example, call `layout` once and retain the faces named by the glyphs.
pub trait TextLayout {
    /// Shape one logical run, e.g. a label in an embedded scene.
    ///
    /// # Parameters
    ///
    /// - `run`: The logical text with its style and direction.
    ///
    /// # Returns
    ///
    /// Positioned glyphs, ink bounds and caret stops relative to the baseline.
    ///
    /// # Errors
    ///
    /// Report missing coverage, malformed text metrics or excessive output.
    fn layout(&self, run: &TextRun) -> Result<ShapedRun, TextLayoutError>;

    /// Return stable data for a selected face, or `None` for an unknown key.
    ///
    /// # Parameters
    ///
    /// - `key`: The face that a shaped glyph names.
    ///
    /// # Returns
    ///
    /// The face bytes and collection index, or `None` for an unknown key.
    fn font_data(&self, key: FontKey) -> Option<FontData>;
}

impl ShapedRun {
    /// Check UTF-8 offsets and retain used faces once per resolution.
    /// For example, two runs with a common fallback share its data.
    ///
    /// # Parameters
    ///
    /// - `source`: The logical text that produced this run.
    /// - `layout`: The adapter that supplies the data for each face.
    /// - `fonts`: The shared cache, which gains an entry for each new face.
    ///
    /// # Returns
    ///
    /// `Ok(())` once `fonts` holds every face that this run uses.
    ///
    /// # Errors
    ///
    /// An unknown face or invalid offset rejects the run. The caller must
    /// discard the partially built scene and its face cache on failure.
    pub fn retain_fonts(
        &self,
        source: &str,
        layout: &dyn TextLayout,
        fonts: &mut FontSet,
    ) -> Result<(), TextLayoutError> {
        if self.caret_stops.is_empty()
            || self
                .caret_stops
                .iter()
                .any(|stop| !source.is_char_boundary(stop.offset as usize))
        {
            return Err(TextLayoutError::InvalidLayout);
        }
        for glyph in &self.glyphs {
            let offset = glyph.cluster as usize;
            if offset >= source.len() || !source.is_char_boundary(offset) {
                return Err(TextLayoutError::InvalidLayout);
            }
            if let std::collections::btree_map::Entry::Vacant(entry) = fonts.entry(glyph.font) {
                entry.insert(
                    layout
                        .font_data(glyph.font)
                        .ok_or(TextLayoutError::MissingFont(glyph.font))?,
                );
            }
        }
        Ok(())
    }
}
