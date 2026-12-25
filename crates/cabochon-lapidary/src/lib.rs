//! Device-independent geometry for Cabochon scenes.

mod geometry;
mod units;

pub use geometry::{Fixed16, GeometryOutOfRange, Point, Rect, Transform};
pub use units::{Emu, LengthOutOfRange, LengthParseError};

pub mod scene;

mod document;
pub use document::{SceneDecodeError, SceneDocument, SceneEncodeError};

mod mapping;
pub use mapping::{BackendPoint, DeviceMapping, DevicePoint, PageMapping, PixelRect, Scale120};

mod text;
pub use text::{
    CaretStop,
    FontData,
    FontKey,
    FontSet,
    ShapedGlyph,
    ShapedRun,
    TextLayout,
    TextLayoutError,
};

mod kernel;
mod resolution;
pub use resolution::*;

#[cfg(doctest)]
mod sealed_contract;
