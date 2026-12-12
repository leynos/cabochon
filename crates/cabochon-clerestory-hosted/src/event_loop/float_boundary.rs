//! Convert native scales and pointer locations before application delivery.
use cabochon_lapidary::{DevicePoint, Scale120};

/// Round to the nearest display lattice step and reject malformed scales.
#[expect(
    clippy::float_arithmetic,
    clippy::cast_sign_loss,
    clippy::cast_possible_truncation,
    reason = "The native scale is rounded once and checked before conversion."
)]
pub(super) fn scale(factor: f64) -> Option<Scale120> {
    let steps = (factor * 120.0).round();
    if !(1.0..=f64::from(u32::MAX)).contains(&steps) {
        return None;
    }
    Scale120::new(steps as u32)
}

/// Include negative, partially covered pointer positions.
#[expect(
    clippy::cast_possible_truncation,
    reason = "Floor to the containing device pixel after checking window coordinate limits."
)]
pub(super) fn pointer(x: f64, y: f64) -> Option<DevicePoint> {
    let range = f64::from(i32::MIN)..=f64::from(i32::MAX);
    if !range.contains(&x) || !range.contains(&y) {
        return None;
    }
    Some(DevicePoint::from_pixels(x.floor() as i64, y.floor() as i64))
}
