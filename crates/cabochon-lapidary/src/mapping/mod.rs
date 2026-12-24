//! Exact display coordinates and explicit rounding at display and page boundaries.

use std::num::NonZeroU32;

pub use crate::kernel::device::PixelRect;
use crate::{
    Emu,
    GeometryOutOfRange,
    Point,
    Rect,
    kernel::device::{PIXEL, Position, quantized, snapped},
};

#[cfg(kani)]
mod kani;

/// Positive display scale measured in steps of 1/120.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Scale120(NonZeroU32);

impl Scale120 {
    /// Construct a display scale. For example 150 denotes 125%, and zero
    /// returns `None` because the inverse would be undefined.
    ///
    /// # Parameters
    ///
    /// - `steps`: Device pixels for each reference pixel, multiplied by 120.
    ///
    /// # Returns
    ///
    /// The scale, or `None` for zero.
    #[must_use]
    pub const fn new(steps: u32) -> Option<Self> {
        match NonZeroU32::new(steps) {
            Some(value) => Some(Self(value)),
            None => None,
        }
    }

    /// Recover the host scale, e.g. 120 for a reference display.
    ///
    /// # Returns
    ///
    /// The positive number of 1/120 steps.
    #[must_use]
    pub const fn steps(self) -> u32 { self.0.get() }
}

impl Position {
    /// Recover the lattice coordinate on or immediately before a device edge.
    fn inverse(self, origin: Emu, scale: Scale120) -> Result<Emu, GeometryOutOfRange> {
        let exact = i128::from(self.whole) * i128::from(PIXEL) + i128::from(self.fraction);
        let raw = exact.div_euclid(i128::from(scale.steps())) + i128::from(origin.to_emu());
        Ok(Emu::from_emu(
            i64::try_from(raw).map_err(|_| GeometryOutOfRange)?,
        )?)
    }
}

/// Exact device coordinates, including fractions smaller than a backend unit.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DevicePoint {
    /// Horizontal position.
    x: Position,
    /// Vertical position.
    y: Position,
}

impl DevicePoint {
    /// Construct an integral pointer position, e.g. `from_pixels(0,0)` for
    /// the display origin.
    ///
    /// # Parameters
    ///
    /// - `x`: Whole device pixels to the right of the display origin.
    /// - `y`: Whole device pixels below the display origin.
    ///
    /// # Returns
    ///
    /// The exact position without a fraction.
    #[must_use]
    pub const fn from_pixels(x: i64, y: i64) -> Self {
        Self {
            x: Position {
                whole: x,
                fraction: 0,
            },
            y: Position {
                whole: y,
                fraction: 0,
            },
        }
    }

    /// Return the containing pixel, e.g. −1 for a displacement of −0.5.
    ///
    /// # Returns
    ///
    /// The horizontal and vertical pixel indices, each floored.
    #[must_use]
    pub const fn pixel(self) -> (i64, i64) { (self.x.whole, self.y.whole) }
}

/// Integer renderer coordinates in 1/256 pixels or points.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct BackendPoint {
    /// Horizontal units.
    pub x: i32,
    /// Vertical units.
    pub y: i32,
}

/// Report a coordinate that a renderer could not represent exactly.
fn units(value: Emu, origin: Emu, factor: u32, unit: i64) -> Result<i32, GeometryOutOfRange> {
    quantized(value, origin, factor, unit).ok_or(GeometryOutOfRange)
}

/// The scene point at device zero and the scale of the current surface.
///
/// # Examples
///
/// ```
/// use cabochon_lapidary::{DeviceMapping, Point, Scale120};
/// let mapping = DeviceMapping {
///     origin: Point::ORIGIN,
///     scale: Scale120::new(150).ok_or("bad scale")?,
/// };
/// let position = mapping.scene_to_device(Point::ORIGIN);
/// assert_eq!(position.pixel(), (0, 0), "origin shifted");
/// assert_eq!(
///     mapping.device_to_scene(position)?,
///     Point::ORIGIN,
///     "inverse shifted"
/// );
/// # Ok::<(),Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DeviceMapping {
    /// Scene position at device zero.
    pub origin: Point,
    /// Positive display scale.
    pub scale: Scale120,
}

impl DeviceMapping {
    /// Preserve the exact projected position, as in [`Self`].
    ///
    /// # Parameters
    ///
    /// - `p`: The position in scene coordinates, in EMU.
    ///
    /// # Returns
    ///
    /// The exact position in device pixels, including its fraction.
    #[must_use]
    pub fn scene_to_device(self, p: Point) -> DevicePoint {
        DevicePoint {
            x: Position::project(p.x, self.origin.x, self.scale.steps()),
            y: Position::project(p.y, self.origin.y, self.scale.steps()),
        }
    }

    /// Map a device position back to the scene, flooring sub-EMU fractions.
    /// See [`Self`] for an exact round trip.
    ///
    /// # Parameters
    ///
    /// - `p`: The position in device pixels.
    ///
    /// # Returns
    ///
    /// The scene position in EMU, floored on each axis.
    ///
    /// # Errors
    ///
    /// An arbitrary pointer position may lie outside the scene domain.
    pub fn device_to_scene(self, p: DevicePoint) -> Result<Point, GeometryOutOfRange> {
        Ok(Point {
            x: p.x.inverse(self.origin.x, self.scale)?,
            y: p.y.inverse(self.origin.y, self.scale)?,
        })
    }

    /// Cover all intersected pixels. For example, an interval from −0.5 to
    /// 0.5 maps to [−1, 1) before any antialiasing margin.
    ///
    /// # Parameters
    ///
    /// - `rect`: The rectangle in scene coordinates, in EMU.
    ///
    /// # Returns
    ///
    /// The smallest rectangle of whole device pixels that encloses the projection.
    #[must_use]
    pub fn snap_out(self, rect: Rect) -> PixelRect {
        snapped(rect, self.origin, self.scale.steps())
    }

    /// Floor to 1/256 pixel, e.g. 320 units for one reference pixel at 125%.
    ///
    /// # Parameters
    ///
    /// - `p`: The position in scene coordinates, in EMU.
    ///
    /// # Returns
    ///
    /// The device position in 1/256 pixels, floored on each axis.
    ///
    /// # Errors
    ///
    /// Rejects either quantized magnitude at or beyond 2^24.
    pub fn to_backend_units(self, p: Point) -> Result<BackendPoint, GeometryOutOfRange> {
        Ok(BackendPoint {
            x: units(p.x, self.origin.x, self.scale.steps(), PIXEL)?,
            y: units(p.y, self.origin.y, self.scale.steps(), PIXEL)?,
        })
    }
}

/// Fixed physical mapping independent of display scale.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PageMapping {
    /// Scene position at page zero.
    pub origin: Point,
}

impl PageMapping {
    /// Floor to 1/256 point, e.g. 18,432 units for one inch.
    ///
    /// # Parameters
    ///
    /// - `p`: The position in scene coordinates, in EMU.
    ///
    /// # Returns
    ///
    /// The page position in 1/256 points, floored on each axis.
    ///
    /// # Errors
    ///
    /// Rejects either quantized magnitude at or beyond 2^24.
    pub fn to_page_units(self, p: Point) -> Result<BackendPoint, GeometryOutOfRange> {
        Ok(BackendPoint {
            x: units(p.x, self.origin.x, 1, 12_700)?,
            y: units(p.y, self.origin.y, 1, 12_700)?,
        })
    }
}
