//! Scalar CPU rasterization with runtime dispatch disabled.

#![cfg(test)]

use fearless_simd::Level;
use vello_cpu::{RenderContext, RenderSettings};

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

#[rstest::rstest]
fn rectangle_matches_integer_mask() {
    use vello_cpu::{
        Pixmap,
        Resources,
        color::{PremulRgba8, palette::css},
        kurbo::Rect,
    };
    let mut surface = context(10, 5);
    surface.set_paint(css::MAGENTA);
    surface.fill_rect(&Rect::new(3., 1., 7., 4.));
    surface.flush();
    let mut pixels = Pixmap::new(10, 5);
    surface.render(&mut pixels, &mut Resources::new());
    assert_eq!(
        pixels.data().len(),
        50,
        "the entire surface must be present"
    );
    let mask = [
        "..........",
        "...####...",
        "...####...",
        "...####...",
        "..........",
    ]
    .concat();
    for (index, (pixel, mark)) in pixels.data().iter().zip(mask.bytes()).enumerate() {
        let alpha = if mark == b'#' { 255 } else { 0 };
        assert_eq!(
            *pixel,
            PremulRgba8 {
                r: alpha,
                g: 0,
                b: alpha,
                a: alpha
            },
            "wrong premultiplied colour at pixel {index}"
        );
    }
}
