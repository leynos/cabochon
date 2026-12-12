//! Exact display coordinates and explicit rounding at display and page boundaries.

use std::num::NonZeroU32;

use crate::{Emu, GeometryOutOfRange, Point, Rect};

#[cfg(kani)]
mod kani;

/// One reference pixel contains 9,525 EMU and each scale step is 1/120.
const DENOMINATOR: i64 = 9_525 * 120;

/// Positive display scale measured in steps of 1/120.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Scale120(NonZeroU32);

impl Scale120 {
    /// Construct a display scale. For example 150 denotes 125%, and zero
    /// returns `None` because the inverse would be undefined.
    #[must_use]
    pub const fn new(steps: u32) -> Option<Self> {
        match NonZeroU32::new(steps) {
            Some(value) => Some(Self(value)),
            None => None,
        }
    }

    /// Recover the host scale, e.g. 120 for a reference display.
    #[must_use]
    pub const fn steps(self) -> u32 { self.0.get() }
}

/// Split before multiplication so each product fits a signed machine word.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct Position {
    /// Floor in physical pixels.
    whole: i64,
    /// Non-negative remainder in units of 1/1,143,000 pixel.
    fraction: i64,
}

impl Position {
    /// Even the largest difference (2^48) times the largest scale, divided
    /// by the denominator, occupies fewer than 61 magnitude bits.
    fn project(value: Emu, origin: Emu, scale: Scale120) -> Self {
        let delta = value.to_emu() - origin.to_emu();
        let factor = i64::from(scale.steps());
        let part = delta.rem_euclid(DENOMINATOR) * factor;
        Self {
            whole: delta.div_euclid(DENOMINATOR) * factor + part.div_euclid(DENOMINATOR),
            fraction: part.rem_euclid(DENOMINATOR),
        }
    }

    /// Recover the lattice coordinate on or immediately before a device edge.
    fn inverse(self, origin: Emu, scale: Scale120) -> Result<Emu, GeometryOutOfRange> {
        let exact = i128::from(self.whole) * i128::from(DENOMINATOR) + i128::from(self.fraction);
        let raw = exact.div_euclid(i128::from(scale.steps())) + i128::from(origin.to_emu());
        Ok(Emu::from_emu(
            i64::try_from(raw).map_err(|_| GeometryOutOfRange)?,
        )?)
    }

    /// Preserve exact edges and round any remaining fraction upwards.
    const fn ceiling(self) -> i64 {
        if self.fraction == 0 {
            self.whole
        } else {
            self.whole + 1
        }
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
    #[must_use]
    pub const fn pixel(self) -> (i64, i64) { (self.x.whole, self.y.whole) }
}

/// Half-open device coverage in physical pixels.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PixelRect {
    /// Included left edge.
    pub left: i64,
    /// Included top edge.
    pub top: i64,
    /// Excluded right edge.
    pub right: i64,
    /// Excluded bottom edge.
    pub bottom: i64,
}

impl PixelRect {
    /// Include one antialiasing pixel per edge. Manually supplied limits
    /// saturate. All [`DeviceMapping::snap_out`] results have headroom.
    #[must_use]
    pub const fn dilated_by_one(self) -> Self {
        Self {
            left: self.left.saturating_sub(1),
            top: self.top.saturating_sub(1),
            right: self.right.saturating_add(1),
            bottom: self.bottom.saturating_add(1),
        }
    }
}

/// Integer renderer coordinates in 1/256 pixels or points.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct BackendPoint {
    /// Horizontal units.
    pub x: i32,
    /// Vertical units.
    pub y: i32,
}

/// Quantize once, after subtracting the physical origin. Both call sites
/// supply positive denominators and a multiplier of at most 2^32 − 1.
fn backend_axis(
    value: Emu,
    origin: Emu,
    factor: u32,
    denominator: i64,
) -> Result<i32, GeometryOutOfRange> {
    narrow(numerator(value, origin, factor).div_euclid(i128::from(denominator)))
}

/// Preserve the displacement in 1/256 units before dividing by the physical scale.
fn numerator(value: Emu, origin: Emu, factor: u32) -> i128 {
    let delta = i128::from(value.to_emu() - origin.to_emu());
    delta * i128::from(factor) * 256
}

/// Only values in the open interval (−2^24, 2^24) reach a renderer.
fn narrow(units: i128) -> Result<i32, GeometryOutOfRange> {
    if units.unsigned_abs() >= 1 << 24 {
        return Err(GeometryOutOfRange);
    }
    i32::try_from(units).map_err(|_| GeometryOutOfRange)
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
    #[must_use]
    pub fn scene_to_device(self, p: Point) -> DevicePoint {
        DevicePoint {
            x: Position::project(p.x, self.origin.x, self.scale),
            y: Position::project(p.y, self.origin.y, self.scale),
        }
    }

    /// Map a device position back to the scene, flooring sub-EMU fractions.
    /// See [`Self`] for an exact round trip.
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
    #[must_use]
    pub fn snap_out(self, rect: Rect) -> PixelRect {
        let low = self.scene_to_device(rect.min());
        let high = self.scene_to_device(rect.max());
        PixelRect {
            left: low.x.whole,
            top: low.y.whole,
            right: high.x.ceiling(),
            bottom: high.y.ceiling(),
        }
    }

    /// Floor to 1/256 pixel, e.g. 320 units for one reference pixel at 125%.
    ///
    /// # Errors
    ///
    /// Rejects either quantized magnitude at or beyond 2^24.
    pub fn to_backend_units(self, p: Point) -> Result<BackendPoint, GeometryOutOfRange> {
        Ok(BackendPoint {
            x: backend_axis(p.x, self.origin.x, self.scale.steps(), DENOMINATOR)?,
            y: backend_axis(p.y, self.origin.y, self.scale.steps(), DENOMINATOR)?,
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
    /// # Errors
    ///
    /// Rejects either quantized magnitude at or beyond 2^24.
    pub fn to_page_units(self, p: Point) -> Result<BackendPoint, GeometryOutOfRange> {
        Ok(BackendPoint {
            x: backend_axis(p.x, self.origin.x, 1, 12_700)?,
            y: backend_axis(p.y, self.origin.y, 1, 12_700)?,
        })
    }
}
