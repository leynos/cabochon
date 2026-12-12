//! Version 1 transfer records and scene-local resource tables.

use base64::{Engine, engine::general_purpose::STANDARD};
use serde::{Deserialize, Serialize};

use super::SceneDecodeError as Error;
use crate::{Emu, Point, Rect, scene as model};

mod content;
mod tree;

/// Complete outbound document.
#[derive(Serialize)]
pub(super) struct Document {
    /// Major format revision.
    pub version: u32,
    /// Root page.
    pub scene: Page,
}

/// Dispatch the version before interpreting the scene payload.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Envelope<'a> {
    /// Requested decoder.
    pub version: u32,
    /// Original JSON, including duplicate keys for the decoder to reject.
    #[serde(borrow)]
    pub scene: &'a serde_json::value::RawValue,
}

/// Target and optional finishing boxes.
#[derive(Serialize, Deserialize)]
enum Target {
    /// Interactive display.
    Screen,
    /// Document output.
    Document,
    /// Trim followed by bleed.
    Print(Bounds, Bounds),
}

/// Mapping onto the destination gamut.
#[derive(Serialize, Deserialize)]
#[serde(remote = "model::ColourIntent")]
enum Intent {
    /// Match relative to paper white.
    RelativeColorimetric,
    /// Preserve appearance.
    Perceptual,
}

/// One independently scoped resource table and its root.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Page {
    /// Physical media rectangle.
    media: Bounds,
    /// Requested output.
    output: Target,
    /// Gamut policy.
    #[serde(with = "Intent")]
    colour: model::ColourIntent,
    /// Local layers in declaration order.
    layers: Vec<Layer>,
    /// Local raster declarations in key order.
    images: Vec<Image>,
    /// Local root group.
    root: tree::Group,
}

/// One layer declaration.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Layer {
    /// Page-local key.
    id: u32,
    /// Layer name.
    name: String,
    /// Screen policy.
    visible: bool,
    /// Print policy.
    printable: bool,
}

/// Raster declaration with base64 payload.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Image {
    /// Local key.
    id: u32,
    /// Standard padded base64.
    png: String,
    /// Declared dimensions.
    pixels: [u32; 2],
    /// Physical width and height.
    size: [i64; 2],
    /// SHA-256 octets.
    digest: [u8; 32],
}

/// Horizontal and vertical coordinates in EMU.
type Pair = [i64; 2];
/// Included minimum and excluded maximum.
type Bounds = [Pair; 2];

/// Export a location without any conversion to floating point.
const fn pair(point: Point) -> Pair { [point.x.to_emu(), point.y.to_emu()] }

/// Preserve half-open edges, including coincident edges on adjacent boxes.
const fn bounds(rect: Rect) -> Bounds { [pair(rect.min()), pair(rect.max())] }

/// Check raw coordinates before constructing an axis.
fn length(value: i64) -> Result<Emu, Error> { Emu::from_emu(value).map_err(|_| Error::Malformed) }

/// Rebuild a location from two checked axes.
fn point([x, y]: Pair) -> Result<Point, Error> {
    Ok(Point {
        x: length(x)?,
        y: length(y)?,
    })
}

/// Reject inverted or empty edges at the interchange boundary.
fn rect([min, max]: Bounds) -> Result<Rect, Error> {
    Rect::new(point(min)?, point(max)?).map_err(|_| Error::Malformed)
}

impl From<&model::Scene> for Page {
    fn from(s: &model::Scene) -> Self {
        let output = match s.output_intent {
            model::OutputIntent::Screen => Target::Screen,
            model::OutputIntent::Document => Target::Document,
            model::OutputIntent::Print(p) => Target::Print(bounds(p.trim), bounds(p.bleed)),
        };
        let layers = s
            .layers
            .iter()
            .map(|l| Layer {
                id: l.id.0,
                name: l.name.clone(),
                visible: l.visible,
                printable: l.printable,
            })
            .collect();
        let images = s
            .images
            .iter()
            .map(|(id, i)| Image {
                id: id.0,
                png: STANDARD.encode(&i.png),
                pixels: i.pixels,
                size: [i.intrinsic.width.to_emu(), i.intrinsic.height.to_emu()],
                digest: i.digest,
            })
            .collect();
        Self {
            media: bounds(s.page.media),
            output,
            colour: s.colour_intent,
            layers,
            images,
            root: tree::Group::from(&s.root),
        }
    }
}

/// A list keeps duplicate keys observable until the second insertion.
fn resources(images: Vec<Image>) -> Result<model::ImageStore, Error> {
    let mut store = model::ImageStore::new();
    for image in images {
        let [w, h] = image.size;
        let resource = model::ImageResource {
            png: STANDARD.decode(image.png).map_err(|_| Error::Malformed)?,
            pixels: image.pixels,
            intrinsic: model::Size {
                width: length(w)?,
                height: length(h)?,
            },
            digest: image.digest,
        };
        if store.insert(model::ImageId(image.id), resource).is_some() {
            return Err(Error::Malformed);
        }
    }
    Ok(store)
}

impl TryFrom<Page> for model::Scene {
    type Error = Error;
    fn try_from(page: Page) -> Result<Self, Error> {
        let output_intent = match page.output {
            Target::Screen => model::OutputIntent::Screen,
            Target::Document => model::OutputIntent::Document,
            Target::Print(trim, bleed) => model::OutputIntent::Print(model::PrintIntent {
                trim: rect(trim)?,
                bleed: rect(bleed)?,
            }),
        };
        let layers = page
            .layers
            .into_iter()
            .map(|l| model::LayerSpec {
                id: model::LayerId(l.id),
                name: l.name,
                visible: l.visible,
                printable: l.printable,
            })
            .collect();
        Ok(Self {
            page: model::PageGeometry {
                media: rect(page.media)?,
            },
            output_intent,
            colour_intent: page.colour,
            layers,
            images: resources(page.images)?,
            root: page.root.try_into()?,
        })
    }
}
