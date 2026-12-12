//! Exercise the demonstration through all public workstations together.

use std::cell::OnceCell;

use cabochon_lapidary::scene::Scene;
use pretty_assertions::assert_eq;
use rstest::fixture;
use rstest_bdd_macros::{given, scenario, then, when};

use super::{Error, observe, sample, within};

/// A behaviour scenario has one immutable input and one publication.
struct Job {
    /// Authored page.
    page: Scene,
    /// Result of the host request.
    outputs: OnceCell<sample::Outputs>,
}
#[fixture]
fn job() -> Result<Job, Error> {
    Ok(Job {
        page: sample::scene()?,
        outputs: OnceCell::new(),
    })
}

#[given("a clipped rotated label with mixed reading directions, an image and a hit region")]
fn given_page(job: &Job) -> Result<(), Error> {
    job.page.validate()?;
    Ok(())
}

#[when("the host renders the page to every workstation")]
fn render(job: &Job) -> Result<(), Error> {
    job.outputs
        .set(sample::render(&job.page)?)
        .map_err(|_| "duplicate request".into())
}

/// Inspect the actual raster, including alpha, independently of the writer.
pub(super) fn pixels(png: &[u8]) -> Result<(u32, u32, Vec<u8>), Error> {
    let mut reader = png::Decoder::new(std::io::Cursor::new(png)).read_info()?;
    let mut data = vec![0; reader.output_buffer_size().ok_or("too large")?];
    let info = reader.next_frame(&mut data)?;
    Ok((info.width, info.height, data))
}

#[then("the page, clip and picking geometry agree")]
fn geometry(job: &Job) -> Result<(), Error> {
    let out = job.outputs.get().ok_or("missing outputs")?;
    let (w, h, data) = pixels(&out.raster)?;
    assert_eq!((w, h), (240, 160), "raster size");
    assert_eq!(out.raster, out.clipboard.png, "preview differs");
    assert_eq!(out.pdf, out.clipboard.pdf, "transfer document differs");
    let (tw, th, _) = pixels(&out.thumbnail)?;
    assert_eq!((tw, th), (120, 80), "thumbnail size");
    assert_eq!(out.screen.pixels().len(), 240 * 160, "display size");
    let at = |x: usize, y: usize| out.hit.identifiers.get(y * 240 + x).copied();
    assert_eq!(at(100, 100), Some(1), "missing rotated target");
    assert_eq!(at(100, 148), Some(0), "target escaped clip");
    for (y, alpha) in [(100, 255), (148, 0)] {
        let index = y * 240 + 100;
        assert_eq!(data.get(index * 4 + 3), Some(&alpha), "raster clip");
        assert_eq!(
            out.screen.rgba().nth(index).and_then(|p| p.last().copied()),
            Some(alpha),
            "screen clip"
        );
    }
    let marks = observe(out.pdf.clone())?;
    let [image] = marks.images.as_slice() else {
        return Err("missing swatch".into());
    };
    within(*image * kurbo::Point::ORIGIN, kurbo::Point::new(81., 15.))?;
    Ok(())
}

#[then("the portable and print documents preserve the shaped text")]
fn text(job: &Job) -> Result<(), Error> {
    let out = job.outputs.get().ok_or("missing outputs")?;
    let document = observe(out.pdf.clone())?;
    let print = observe(out.print.clone())?;
    assert_eq!(document.glyphs, print.glyphs, "print moved text");
    let painted = document
        .glyphs
        .iter()
        .map(|(s, _)| s.as_str())
        .collect::<String>();
    assert_eq!(painted, "Blue בא", "wrong paint order");
    let accessible: serde_json::Value = serde_json::from_slice(&out.accessible)?;
    assert_eq!(
        accessible
            .pointer("/contents/0/label")
            .and_then(serde_json::Value::as_str),
        Some("Blue אב"),
        "wrong logical order"
    );
    Ok(())
}

#[scenario(path = "tests/features/parity.feature")]
fn all_devices(job: Result<Job, Error>) -> Result<(), Error> { Ok(()) }
