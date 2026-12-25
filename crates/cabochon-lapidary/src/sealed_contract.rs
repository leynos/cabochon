//! Compile-time contract for the types whose guarantees rest on private fields.
//!
//! A doctest builds as a separate crate, so it sees what an application sees.
//! Each `compile_fail` block names the error it expects. A block that fails for
//! another reason, such as a renamed type, therefore fails the suite. Each private
//! field of a larger type has its own block, because one block passes while any
//! field it names stays private.
//!
//! The checked constructors build every sealed value:
//!
//! ```rust
//! use cabochon_lapidary::{DevicePoint, Emu, Fixed16, Point, Rect, Scale120};
//!
//! let near = Point {
//!     x: Emu::ZERO,
//!     y: Emu::ZERO,
//! };
//! let far = Point {
//!     x: Emu::from_points(1)?,
//!     y: Emu::from_points(1)?,
//! };
//! let _page: Rect = Rect::new(near, far)?;
//! let _half: Fixed16 = Fixed16::from_bits(0x8000);
//! let _scale: Scale120 = Scale120::new(120).ok_or("zero scale")?;
//! let _device: DevicePoint = DevicePoint::from_pixels(1, 1);
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! `Emu` cannot skip the coordinate range check:
//!
//! ```compile_fail,E0423
//! let _ = cabochon_lapidary::Emu(i64::MAX);
//! ```
//!
//! `Rect` cannot skip the corner order check:
//!
//! ```compile_fail,E0451
//! use cabochon_lapidary::{Emu, Point, Rect};
//!
//! let corner = Point { x: Emu::ZERO, y: Emu::ZERO };
//! let _ = Rect { min: corner, max: corner };
//! ```
//!
//! An existing `Rect` cannot move either corner:
//!
//! ```compile_fail,E0616
//! fn edit(rect: &mut cabochon_lapidary::Rect) { rect.min = rect.max(); }
//! ```
//!
//! ```compile_fail,E0616
//! fn edit(rect: &mut cabochon_lapidary::Rect) { rect.max = rect.min(); }
//! ```
//!
//! `Fixed16` cannot take an integer that does not say it holds raw bits:
//!
//! ```compile_fail,E0423
//! let _ = cabochon_lapidary::Fixed16(1);
//! ```
//!
//! `Scale120` cannot skip its constructor:
//!
//! ```compile_fail,E0423
//! let _ = cabochon_lapidary::Scale120(std::num::NonZeroU32::MIN);
//! ```
//!
//! `DevicePoint` cannot take an unnormalized position:
//!
//! ```compile_fail,E0451
//! let _ = cabochon_lapidary::DevicePoint { x: todo!(), y: todo!() };
//! ```
//!
//! An existing `DevicePoint` exposes neither coordinate:
//!
//! ```compile_fail,E0616
//! fn edit(point: &mut cabochon_lapidary::DevicePoint) { let _ = &mut point.x; }
//! ```
//!
//! ```compile_fail,E0616
//! fn edit(point: &mut cabochon_lapidary::DevicePoint) { let _ = &mut point.y; }
//! ```
//!
//! `ResolvedScene` cannot change after resolution:
//!
//! ```compile_fail,E0616
//! fn edit(scene: &mut cabochon_lapidary::ResolvedScene) { let _ = &mut scene.media; }
//! ```
//!
//! ```compile_fail,E0616
//! fn edit(scene: &mut cabochon_lapidary::ResolvedScene) { let _ = &mut scene.intent; }
//! ```
//!
//! ```compile_fail,E0616
//! fn edit(scene: &mut cabochon_lapidary::ResolvedScene) { let _ = &mut scene.colour; }
//! ```
//!
//! ```compile_fail,E0616
//! fn edit(scene: &mut cabochon_lapidary::ResolvedScene) { let _ = &mut scene.items; }
//! ```
//!
//! ```compile_fail,E0616
//! fn edit(scene: &mut cabochon_lapidary::ResolvedScene) { let _ = &mut scene.groups; }
//! ```
//!
//! ```compile_fail,E0616
//! fn edit(scene: &mut cabochon_lapidary::ResolvedScene) { let _ = &mut scene.hits; }
//! ```
//!
//! ```compile_fail,E0616
//! fn edit(scene: &mut cabochon_lapidary::ResolvedScene) { let _ = &mut scene.fonts; }
//! ```
//!
//! ```compile_fail,E0616
//! fn edit(scene: &mut cabochon_lapidary::ResolvedScene) { let _ = &mut scene.accessible; }
//! ```
