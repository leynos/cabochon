//! Single-threaded CPU playback of resolved scene operations.

mod paths;
#[cfg(test)]
mod tests;

use std::{collections::BTreeMap, io::Cursor, sync::Arc};

use cabochon_lapidary::{
    Content,
    FontKey,
    ResolvedItem,
    ResolvedScene,
    ShapedRun,
    scene::{ImageResource, TextNode},
};
use fearless_simd::Level;
use vello_cpu::{
    Glyph,
    Image,
    ImageSource,
    Pixmap,
    RenderContext,
    RenderSettings,
    Resources,
    kurbo::{Affine, Rect},
    peniko::{Blob, FontData, ImageSampler},
};

use crate::{
    RasterRequest,
    RenderError,
    WorkstationKind,
    float_boundary::{glyph_position, image_scale, reference},
    image,
};

/// Construct a single-threaded target, for example a 16 by 16 icon.
fn context(width: u16, height: u16) -> RenderContext {
    RenderContext::new_with(
        width,
        height,
        RenderSettings {
            level: Level::fallback(),
            num_threads: 0,
        },
    )
}

/// Publish a completed image only after every item has rendered.
pub(crate) struct Frame {
    /// Premultiplied pixels.
    pixels: Pixmap,
    /// Identify the caller when encoding fails.
    target: WorkstationKind,
}

impl Frame {
    /// Borrow only the completed samples in one checked destination span.
    pub(crate) fn samples(
        &self,
        span: std::ops::Range<usize>,
    ) -> Option<impl Iterator<Item = u32> + '_> {
        Some(
            self.pixels
                .data()
                .get(span)?
                .iter()
                .map(|sample| sample.to_u32()),
        )
    }

    /// Encode straight-alpha PNG, e.g. for a clipboard preview.
    pub(crate) fn encode(self) -> Result<Vec<u8>, RenderError> {
        self.pixels.into_png().map_err(|_| RenderError::Backend {
            workstation: self.target,
            node: None,
        })
    }
}

/// A render owns its resources until the deferred command list has flushed.
struct Painter {
    /// Retained CPU commands.
    ctx: RenderContext,
    /// Glyph cache shared by all placements.
    resources: Resources,
    /// Face blobs retain their identity across placements.
    fonts: BTreeMap<FontKey, FontData>,
    /// Remaining decoded pixels, including repeated placements.
    budget: u32,
    /// Requested target.
    target: WorkstationKind,
}

impl Painter {
    /// One failed operation aborts the entire frame.
    fn draw(&mut self, item: &ResolvedItem, view: RasterRequest) -> Result<(), RenderError> {
        if let Some(bounds) = item.bounds {
            let rect = view.mapping.snap_out(bounds).dilated_by_one();
            let outside = rect.right <= 0
                || rect.bottom <= 0
                || rect.left >= i64::from(view.width)
                || rect.top >= i64::from(view.height);
            if outside {
                return Ok(());
            }
        }
        paths::begin(&mut self.ctx, item, view.mapping)?;
        match &item.content {
            Content::Shape(shape) => paths::draw(&mut self.ctx, shape),
            Content::Text(node, run) => self.text(item, node, run)?,
            Content::Image(node, data) => self.image(item, node.bounds, data)?,
        }
        self.ctx.pop_clip();
        for _ in &item.clip.polygons {
            self.ctx.pop_clip();
        }
        Ok(())
    }

    /// Play already shaped glyphs. Only adjacent glyphs with the same face batch.
    fn text(
        &mut self,
        item: &ResolvedItem,
        node: &TextNode,
        run: &ShapedRun,
    ) -> Result<(), RenderError> {
        let invalid = || RenderError::GeometryOutOfRange {
            node: item.path.clone(),
        };
        let failure = || RenderError::Backend {
            workstation: self.target,
            node: Some(item.path.clone()),
        };
        let size = glyph_position(node.run.font.size).ok_or_else(invalid)?;
        let offset = Affine::translate((reference(node.origin.x), reference(node.origin.y)));
        self.ctx.set_transform(*self.ctx.transform() * offset);
        self.ctx.set_paint(paths::ink(node.run.colour));
        for group in run.glyphs.chunk_by(|a, b| a.font == b.font) {
            let first = group.first().ok_or_else(failure)?;
            let face = self.fonts.get(&first.font).ok_or_else(failure)?;
            let mut glyphs = Vec::with_capacity(group.len());
            for glyph in group {
                let x = glyph_position(glyph.origin.x).ok_or_else(invalid)?;
                let y = glyph_position(glyph.origin.y).ok_or_else(invalid)?;
                glyphs.push(Glyph {
                    id: glyph.glyph_id,
                    x,
                    y,
                });
            }
            self.ctx
                .glyph_run(&mut self.resources, face)
                .font_size(size)
                .hint(false)
                .fill_glyphs(glyphs.iter().copied())
                .map_err(|_| failure())?;
        }
        Ok(())
    }

    /// Charge the declared dimensions before decoding compressed samples.
    fn image(
        &mut self,
        item: &ResolvedItem,
        bounds: cabochon_lapidary::Rect,
        data: &ImageResource,
    ) -> Result<(), RenderError> {
        image::validate(data, &item.path, &mut self.budget, self.target)?;
        let source = Pixmap::from_png(Cursor::new(&data.png)).map_err(|_| {
            RenderError::UndecodableImage {
                node: item.path.clone(),
            }
        })?;
        let brush = Image {
            image: ImageSource::Pixmap(Arc::new(source)),
            sampler: ImageSampler::default(),
        };
        self.ctx.set_paint(brush);
        self.ctx
            .set_paint_transform(Affine::new(image_scale(bounds, data.pixels)));
        self.ctx.fill_rect(&Rect::new(
            reference(bounds.min().x),
            reference(bounds.min().y),
            reference(bounds.max().x),
            reference(bounds.max().y),
        ));
        Ok(())
    }
}

/// Render a bounded viewport. The caller never sees partial output.
pub(crate) fn render(
    scene: &ResolvedScene,
    view: RasterRequest,
    target: WorkstationKind,
) -> Result<Frame, RenderError> {
    paint(scene, view, target, &[])
}

/// An empty clip list requests the entire target. Interactive no-ops bypass
/// this function so they never accidentally repaint a full frame.
pub(crate) fn paint(
    scene: &ResolvedScene,
    view: RasterRequest,
    target: WorkstationKind,
    clip: &[cabochon_lapidary::PixelRect],
) -> Result<Frame, RenderError> {
    let count = u32::from(view.width) * u32::from(view.height);
    if !(1..=image::PIXELS).contains(&count) {
        return Err(RenderError::ResourceLimit {
            workstation: target,
            node: None,
        });
    }
    let fonts = scene
        .fonts()
        .iter()
        .filter(|(_, face)| crate::text::readable(face))
        .map(|(key, font)| {
            (
                *key,
                FontData::new(Blob::new(Arc::new(font.bytes.clone())), font.index),
            )
        })
        .collect();
    let mut painter = Painter {
        ctx: context(view.width, view.height),
        resources: Resources::new(),
        fonts,
        budget: image::PIXELS,
        target,
    };
    if !clip.is_empty() {
        paths::restrict(&mut painter.ctx, clip)?;
    }
    for item in scene.items() {
        painter.draw(item, view)?;
    }
    if !clip.is_empty() {
        painter.ctx.pop_clip();
    }
    let mut pixels = Pixmap::new(view.width, view.height);
    painter.ctx.flush();
    painter.ctx.render(&mut pixels, &mut painter.resources);
    Ok(Frame { pixels, target })
}

/// Undo Vello's native word packing without assuming a host byte order.
pub(crate) const fn rgba(pixel: u32) -> [u8; 4] {
    vello_cpu::color::PremulRgba8::from_u32(pixel).to_u8_array()
}
