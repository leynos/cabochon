//! Verify the scalar render context against a fixed mask.
use super::context;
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
