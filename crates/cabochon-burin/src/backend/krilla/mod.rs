//! Replay resolved operations into a single bounded vector page.

mod geometry;
mod tags;
mod text;

use std::collections::BTreeMap;

use cabochon_lapidary::{
    Content,
    FontKey,
    Point,
    ResolvedItem,
    ResolvedScene,
    scene::OutputIntent,
};
use krilla::{
    Document,
    SerializeSettings,
    configure::{Archival, ConfigurationBuilder},
    geom::{Size, Transform},
    image::Image,
    metadata::{DateTime, Metadata},
    page::PageSettings,
    surface::Surface,
    text::Font,
};
use tags::Tags;

use crate::{RenderError, WorkstationKind, image};

/// Resource accounting belongs to the page, including nested subscenes.
struct Page {
    /// Omit the physical page offset from the PDF coordinate system.
    base: Point,
    /// Remaining image pixels.
    budget: u32,
    /// Originating request.
    target: WorkstationKind,
    /// Retained fonts shared by all occurrences.
    fonts: BTreeMap<FontKey, Font>,
    /// Associations between drawing commands and semantic structure.
    tags: Tags,
}

impl Page {
    /// Build the resource index before opening a surface.
    fn prepare(scene: &ResolvedScene, target: WorkstationKind) -> Option<Self> {
        let mut fonts = BTreeMap::new();
        for (key, data) in scene.fonts() {
            let face = Font::new(data.bytes.to_vec().into(), data.index)?;
            fonts.insert(*key, face);
        }
        let mut tags = Tags::default();
        tags.index(scene.accessibility_nodes());
        Some(Self {
            base: scene.media().min(),
            budget: image::PIXELS,
            target,
            fonts,
            tags,
        })
    }

    /// Balance the graphics stack even when decoding or glyph placement fails.
    fn draw(&mut self, s: &mut Surface<'_>, item: &ResolvedItem) -> Result<(), RenderError> {
        let invalid = || RenderError::GeometryOutOfRange {
            node: item.path.clone(),
        };
        geometry::begin(s, item, self.base).ok_or_else(invalid)?;
        self.tags.start(s, item);
        let result = match &item.content {
            Content::Shape(shape) => geometry::draw(s, shape).ok_or_else(invalid),
            Content::Text(node, run) => text::draw(s, &self.fonts, node, run).ok_or_else(invalid),
            Content::Image(node, data) => self.bitmap(s, item, (node.bounds, data)),
        };
        s.end_tagged();
        s.pop();
        s.pop();
        for _ in &item.clip.polygons {
            s.pop();
        }
        result
    }

    /// Validate the same pixel budget as the raster route before decoding.
    fn bitmap(
        &mut self,
        s: &mut Surface<'_>,
        item: &ResolvedItem,
        (bounds, data): (
            cabochon_lapidary::Rect,
            &cabochon_lapidary::scene::ImageResource,
        ),
    ) -> Result<(), RenderError> {
        image::validate(data, &item.path, &mut self.budget, self.target)?;
        let invalid = || RenderError::GeometryOutOfRange {
            node: item.path.clone(),
        };
        let rect = geometry::area(bounds, Point::ORIGIN).ok_or_else(invalid)?;
        let size = Size::from_wh(rect.width(), rect.height()).ok_or_else(invalid)?;
        let image = Image::from_png(data.png.clone().into(), false).map_err(|_| {
            RenderError::UndecodableImage {
                node: item.path.clone(),
            }
        })?;
        s.push_transform(&Transform::from_translate(rect.left(), rect.top()));
        s.draw_image(image, size);
        s.pop();
        Ok(())
    }
}

/// Preserve physical finishing boxes after translating the media origin.
fn settings(scene: &ResolvedScene) -> Option<PageSettings> {
    let base = scene.media().min();
    let media = geometry::area(scene.media(), base)?;
    let page = PageSettings::from_wh(media.width(), media.height())?;
    if let OutputIntent::Print(intent) = scene.intent() {
        return Some(
            page.with_trim_box(Some(geometry::area(intent.trim, base)?))
                .with_bleed_box(Some(geometry::area(intent.bleed, base)?)),
        );
    }
    Some(page)
}

/// The archival validator controls the sRGB output intent for print jobs.
fn document(scene: &ResolvedScene, target: WorkstationKind) -> Option<Document> {
    let mut options = SerializeSettings {
        enable_tagging: true,
        ..SerializeSettings::default()
    };
    if target == WorkstationKind::Print {
        options.configuration = ConfigurationBuilder::new()
            .with_archival_validator(Archival::A2_B)
            .finish()
            .ok()?;
    }
    let mut doc = Document::new_with(options);
    doc.set_metadata(
        Metadata::new()
            .title("Cabochon".into())
            .creator("Burin".into())
            .keywords(
                scene
                    .items()
                    .iter()
                    .enumerate()
                    .filter(|(_, item)| !item.printable)
                    .map(|(i, _)| format!("screen-only-{i}"))
                    .collect(),
            )
            .creation_date(DateTime::new(2026)),
    );
    Some(doc)
}

/// Publish only a fully serialized and validated document.
pub(crate) fn render(
    scene: &ResolvedScene,
    target: WorkstationKind,
) -> Result<Vec<u8>, RenderError> {
    let failure = || RenderError::Backend {
        workstation: target,
        node: None,
    };
    let page_settings = settings(scene).ok_or(RenderError::ResourceLimit {
        workstation: target,
        node: None,
    })?;
    let mut state = Page::prepare(scene, target).ok_or_else(failure)?;
    let mut doc = document(scene, target).ok_or_else(failure)?;
    let mut page = doc.start_page_with(page_settings);
    let mut surface = page.surface();
    for item in scene.items() {
        state.draw(&mut surface, item)?;
    }
    surface.finish();
    page.finish();
    doc.set_tag_tree(state.tags.finish(scene.accessibility_nodes()));
    doc.finish().map_err(|_| failure())
}
