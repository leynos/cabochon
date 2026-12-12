//! Independent PDF content-stream interpreter for physical placement checks.

use hayro_interpret::{
    BlendMode,
    ClipPath,
    Context,
    Device,
    DrawMode,
    DrawProps,
    Image,
    ImageDrawProps,
    InterpreterCache,
    InterpreterSettings,
    RectExt,
    SoftMask,
    TransformExt,
    font::GlyphRun,
    hayro_cmap::BfString,
    hayro_syntax::Pdf,
    interpret_page,
};
use kurbo::{Affine, BezPath, Point};

/// Observations in top-left page coordinates, measured in points.
#[derive(Default)]
pub(super) struct Recording {
    /// Transformed outlines and fill paths.
    pub paths: Vec<BezPath>,
    /// Effective clip paths as they are pushed.
    pub clips: Vec<BezPath>,
    /// `ToUnicode` text and baseline origin in painting order.
    pub glyphs: Vec<(String, Point)>,
    /// Placement of image pixels from the top-left sample.
    pub images: Vec<Affine>,
    /// Marked content identifiers from the page stream.
    pub marked: Vec<i32>,
}

impl<'a> Device<'a> for Recording {
    fn draw_path(&mut self, path: &BezPath, props: DrawProps<'a>, _: &DrawMode) {
        self.paths.push(props.transform * path.clone());
    }
    fn push_clip_path(&mut self, clip: &ClipPath) { self.clips.push(clip.path.clone()); }
    fn push_transparency_group(&mut self, _: f32, _: Option<SoftMask<'a>>, _: BlendMode) {}
    fn draw_glyph_run(&mut self, run: &GlyphRun<'_, 'a>, props: DrawProps<'a>, _: &DrawMode) {
        for glyph in run.glyphs() {
            let text = match glyph.as_unicode() {
                Some(BfString::Char(ch)) => ch.to_string(),
                Some(BfString::String(value)) => value,
                None => String::from("\u{fffd}"),
            };
            self.glyphs
                .push((text, props.transform * glyph.transform() * Point::ORIGIN));
        }
    }
    fn draw_image(&mut self, _: Image<'a, '_>, props: ImageDrawProps<'a>) {
        self.images.push(props.transform);
    }
    fn pop_clip(&mut self) {}
    fn pop_transparency_group(&mut self) {}
    fn begin_marked_content(&mut self, _: &[u8], id: Option<i32>) { self.marked.extend(id); }
}

/// Read a one-page fixture without consulting its source scene.
pub(super) fn observe(bytes: Vec<u8>) -> Result<Recording, Box<dyn std::error::Error>> {
    let pdf = Pdf::new(bytes).map_err(|e| format!("PDF parse failed: {e:?}"))?;
    let [page] = pdf.pages().as_ref() else {
        return Err("expected one page".into());
    };
    let cache = InterpreterCache::new();
    let mut ctx = Context::new(
        page.initial_transform(true).to_kurbo(),
        page.media_box().to_kurbo(),
        &cache,
        pdf.xref(),
        InterpreterSettings::default(),
    );
    let mut recording = Recording::default();
    interpret_page(page, &mut ctx, &mut recording);
    Ok(recording)
}
