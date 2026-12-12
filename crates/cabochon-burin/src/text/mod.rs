//! Shape logical text once with explicitly supplied static faces.

use std::{collections::BTreeMap, sync::Arc};

use cabochon_lapidary::{
    FontData,
    FontKey,
    FontSet,
    ShapedRun,
    TextLayout,
    TextLayoutError,
    scene::{TextDirection, TextRun},
};
use fontique::{Blob, Collection, CollectionOptions};
use parley::{
    BaseDirection,
    FontContext,
    FontFamily,
    FontFamilyName,
    LayoutContext,
    StyleProperty,
};
use skrifa::{FontRef, MetadataProvider};
use unicode_segmentation::UnicodeSegmentation;

use crate::float_boundary::EM;
mod position;

/// Ordered fallback faces. Each entry must contain a single static face.
pub type FontCollectionSpec = Vec<Arc<[u8]>>;

/// Registration failed before a layout session was published.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum FontLoadError {
    /// Supply at least one font and at most 256 faces.
    #[error("invalid face count")]
    Count,
    /// Malformed bytes, a collection, or a duplicate family.
    #[error("invalid or duplicate face at {0:?}")]
    Invalid(FontKey),
}

/// Session-local face registry, isolated from desktop font discovery.
pub struct ParleyTextLayout {
    /// Registered collection cloned per layout to isolate cache mutation.
    context: FontContext,
    /// Registration order, used after the requested family.
    names: Vec<String>,
    /// Match shaped faces by blob identity, without scanning font bytes.
    keys: BTreeMap<u64, FontKey>,
    /// Physical resources retained by resolved scenes.
    faces: FontSet,
}

impl ParleyTextLayout {
    /// Register one regular face per family in fallback order.
    ///
    /// # Errors
    ///
    /// Reject an empty, oversized or ambiguous registration.
    ///
    /// # Examples
    ///
    /// ```
    /// use cabochon_burin::ParleyTextLayout;
    /// let layout = ParleyTextLayout::new(vec![cabochon_fonts::LATIN.into()])?;
    /// # Ok::<(), cabochon_burin::FontLoadError>(())
    /// ```
    pub fn new(fonts: FontCollectionSpec) -> Result<Self, FontLoadError> {
        if !(1..=256).contains(&fonts.len()) {
            return Err(FontLoadError::Count);
        }
        let mut session = Self {
            context: FontContext {
                collection: Collection::new(CollectionOptions {
                    shared: false,
                    system_fonts: false,
                }),
                source_cache: fontique::SourceCache::default(),
            },
            names: vec![],
            keys: BTreeMap::new(),
            faces: FontSet::new(),
        };
        for (index, bytes) in (0u32..).zip(fonts) {
            session.register(FontKey(index), bytes)?;
        }
        Ok(session)
    }

    /// Keep blob and domain identities in lockstep for one face.
    fn register(&mut self, key: FontKey, bytes: Arc<[u8]>) -> Result<(), FontLoadError> {
        let blob = Blob::new(Arc::new(bytes.clone()));
        let id = blob.id();
        let collection = &mut self.context.collection;
        let entries = collection.register_fonts(blob, None);
        let [(family, faces)] = entries.as_slice() else {
            return Err(FontLoadError::Invalid(key));
        };
        let name = collection
            .family_name(*family)
            .ok_or(FontLoadError::Invalid(key))?
            .to_owned();
        if !matches!(faces.as_slice(), [face] if face.axes().is_empty() && face.index()==0)
            || self.names.contains(&name)
        {
            return Err(FontLoadError::Invalid(key));
        }
        self.names.push(name);
        self.keys.insert(id, key);
        self.faces.insert(key, FontData { bytes, index: 0 });
        Ok(())
    }
}

/// Logical byte ranges, coalesced before shaping so that ligatures survive.
type Selection<'a> = (std::ops::Range<usize>, &'a str);

impl ParleyTextLayout {
    /// A partial match can separate a combining mark from its base.
    fn selections(&self, run: &TextRun) -> Result<Vec<Selection<'_>>, TextLayoutError> {
        let mut maps = Vec::new();
        for (name, face) in self.names.iter().zip(self.faces.values()) {
            let font = FontRef::new(&face.bytes).map_err(|_| TextLayoutError::InvalidLayout)?;
            maps.push((name.as_str(), font.charmap()));
        }
        maps.sort_by_key(|(name, _)| !name.eq_ignore_ascii_case(&run.font.family));
        let mut spans: Vec<Selection<'_>> = Vec::new();
        for (start, cluster) in run.text.grapheme_indices(true) {
            let (name, _) = maps
                .iter()
                .find(|(_, map)| covers(map, cluster))
                .ok_or(TextLayoutError::NoFontCovers)?;
            let end = start + cluster.len();
            if let Some((range, previous)) = spans.last_mut()
                && previous == name
            {
                range.end = end;
            } else {
                spans.push((start..end, name));
            }
        }
        Ok(spans)
    }
}

/// Join controls and emoji presentation selectors need no standalone glyph.
fn covers(map: &skrifa::charmap::Charmap<'_>, cluster: &str) -> bool {
    cluster
        .chars()
        .all(|c| matches!(c, '\u{200c}' | '\u{200d}' | '\u{fe0f}') || map.map(c).is_some())
}

impl TextLayout for ParleyTextLayout {
    fn layout(&self, run: &TextRun) -> Result<ShapedRun, TextLayoutError> {
        if run.font.size.to_emu() <= 0 || run.text.contains(['\n', '\r']) {
            return Err(TextLayoutError::InvalidLayout);
        }
        let mut fonts = self.context.clone();
        let mut layouts = LayoutContext::<()>::new();
        let mut builder = layouts.ranged_builder(&mut fonts, &run.text, 1.0, false);
        builder.set_base_direction(match run.direction {
            TextDirection::Ltr => BaseDirection::Ltr,
            TextDirection::Rtl => BaseDirection::Rtl,
        });
        for (range, name) in self.selections(run)? {
            builder.push(FontFamily::Single(FontFamilyName::named(name)), range);
        }
        builder.push_default(StyleProperty::FontSize(EM));
        builder.push_default(StyleProperty::Locale(Some(
            run.language
                .0
                .parse()
                .map_err(|_| TextLayoutError::InvalidLayout)?,
        )));
        let mut layout = builder.build(&run.text);
        layout.break_all_lines(None);
        position::shape(&layout, run.font.size, &self.keys)
    }
    fn font_data(&self, key: FontKey) -> Option<FontData> { self.faces.get(&key).cloned() }
}

/// Glifo assumes this lookup succeeds. A custom layout may supply a
/// synthetic face, for example when exercising geometry without a font.
pub(crate) fn readable(face: &FontData) -> bool {
    FontRef::from_index(&face.bytes, face.index).is_ok()
}
