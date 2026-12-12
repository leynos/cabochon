//! Compare complete frames after each edit and inspect actual write intervals.

use cabochon_burin::{InteractiveSurface, RasterRequest};
use cabochon_lapidary::{
    Damage,
    ResolvedScene,
    damage,
    scene::{Colour, Node, Scene},
};
use googletest::verify_true;
use pretty_assertions::assert_eq;
use rstest::rstest;

use super::{Error, image_scene, page, point, snapshot, view};

/// Build a fresh frame, independent of any damage supplied to incremental draws.
fn full(scene: &ResolvedScene, view: RasterRequest) -> Result<InteractiveSurface, Error> {
    let mut surface = InteractiveSurface::new(view.width, view.height)?;
    surface.redraw(scene, &Damage::default(), &view.mapping)?;
    Ok(surface)
}

/// Change both placement and paint so stale pixels are observable.
fn edit(scene: &mut Scene, x: i32, channel: u16) -> Result<(), Error> {
    let [Node::Group(group)] = scene.root.children.as_mut_slice() else {
        return Err("missing group".into());
    };
    let [Node::Shape(shape)] = group.children.as_mut_slice() else {
        return Err("missing shape".into());
    };
    shape.paint.fill = Some(Colour {
        red: channel,
        green: 65535 - channel,
        blue: 128,
        alpha: 65535,
    });
    group.transform.tx = point(x, 0).x;
    Ok(())
}

#[rstest]
fn clipped_recolour(
    page: Result<Scene, Error>,
    view: Result<RasterRequest, Error>,
) -> Result<(), Error> {
    let mut source = page?;
    let request = view?;
    let old = snapshot(&source)?;
    let mut surface = full(&old, request)?;
    edit(&mut source, 4, 0)?;
    let new = snapshot(&source)?;
    let report = surface.redraw(&new, &damage(&old, &new), &request.mapping)?;
    assert_eq!(
        surface.pixels(),
        full(&new, request)?.pixels(),
        "incomplete repaint"
    );
    verify_true!(!report.writes.is_empty()).map_err(|e| e.to_string())?;
    // The control hull includes the final vertex at x=36. Its one-EMU
    // cell snaps out to 37, then antialiasing adds one more pixel.
    for span in report.writes {
        let col = span.start.rem_euclid(64);
        verify_true!(col == 3 && col + span.len() == 38).map_err(|e| e.to_string())?;
    }
    let noop = surface.redraw(&new, &Damage::default(), &request.mapping)?;
    verify_true!(noop.writes.is_empty()).map_err(|e| e.to_string())?;
    Ok(())
}

#[rstest]
fn failure_preserves_frame(
    page: Result<Scene, Error>,
    view: Result<RasterRequest, Error>,
) -> Result<(), Error> {
    let request = view?;
    let scene = snapshot(&page?)?;
    let mut surface = full(&scene, request)?;
    let before = surface.pixels().to_vec();
    let corrupt = image_scene(vec![1, 2], 1)?;
    verify_true!(
        surface
            .redraw(&corrupt, &Damage::default(), &request.mapping)
            .is_err()
    )
    .map_err(|e| e.to_string())?;
    assert_eq!(
        surface.pixels(),
        before.as_slice(),
        "failed render published"
    );
    let result = surface.redraw(&scene, &Damage::default(), &request.mapping)?;
    verify_true!(result.writes.is_empty()).map_err(|e| e.to_string())?;
    Ok(())
}

proptest::proptest! {
    #![proptest_config(proptest::test_runner::Config::with_cases(32))]
    #[test]
    fn incremental_matches_fresh(edits in proptest::collection::vec((-20..53,0_u16..=65535),1..=8)){
        let mut source=page().expect("page");
        let request=view().expect("viewport");
        let mut scene=snapshot(&source).expect("snapshot");
        let mut surface=full(&scene,request).expect("first frame");
        for (x,colour) in edits{
            edit(&mut source,x,colour).expect("apply edit");
            let next=snapshot(&source).expect("edited snapshot");
            let changed=damage(&scene,&next);
            surface.redraw(&next,&changed,&request.mapping).expect("incremental");
            let fresh=full(&next,request).expect("fresh frame");
            proptest::prop_assert_eq!(surface.pixels(),fresh.pixels(),"stale frame at x={}",x);
            scene=next;
        }
    }
}

#[rstest]
fn expose_and_remap(
    page: Result<Scene, Error>,
    view: Result<RasterRequest, Error>,
) -> Result<(), Error> {
    let scene = snapshot(&page?)?;
    let mut request = view?;
    let mut surface = full(&scene, request)?;
    let area = cabochon_lapidary::Rect::new(point(8, 8), point(10, 10))?;
    let other = cabochon_lapidary::Rect::new(point(9, 8), point(11, 10))?;
    let expose = Damage {
        regions: vec![area, other],
    };
    let report = surface.redraw(&scene, &expose, &request.mapping)?;
    let expected: Vec<_> = (7..11).map(|y| 64 * y + 7..64 * y + 12).collect();
    assert_eq!(
        report.writes, expected,
        "overlapping exposure repainted more than once"
    );
    request.mapping.origin = point(1, 0);
    let changed = surface.redraw(&scene, &Damage::default(), &request.mapping)?;
    assert_eq!(
        changed.writes.len(),
        32,
        "new viewport must refresh every row"
    );
    assert_eq!(
        surface.pixels(),
        full(&scene, request)?.pixels(),
        "viewport change left stale ink"
    );
    Ok(())
}

#[rstest]
fn reject_unbounded_damage(
    page: Result<Scene, Error>,
    view: Result<RasterRequest, Error>,
) -> Result<(), Error> {
    verify_true!(InteractiveSurface::new(0, 1).is_err()).map_err(|e| e.to_string())?;
    let scene = snapshot(&page?)?;
    let request = view?;
    let mut surface = full(&scene, request)?;
    let before = surface.pixels().to_vec();
    let other = cabochon_lapidary::Rect::new(point(4, 4), point(40, 28))?;
    let repeated = Damage {
        regions: [scene.media(), other].repeat(5000),
    };
    verify_true!(surface.redraw(&scene, &repeated, &request.mapping).is_err())
        .map_err(|e| e.to_string())?;
    assert_eq!(
        surface.pixels(),
        before.as_slice(),
        "budget failure published a frame"
    );
    Ok(())
}

#[rstest]
fn offscreen_exposure_and_work_limit(
    page: Result<Scene, Error>,
    view: Result<RasterRequest, Error>,
) -> Result<(), Error> {
    let scene = snapshot(&page?)?;
    let request = view?;
    let mut surface = full(&scene, request)?;
    let distant = cabochon_lapidary::Rect::new(point(70, 70), point(71, 71))?;
    let offscreen = Damage {
        regions: vec![distant],
    };
    let report = surface.redraw(&scene, &offscreen, &request.mapping)?;
    verify_true!(report.writes.is_empty()).map_err(|e| e.to_string())?;
    let a = cabochon_lapidary::Rect::new(point(1, 1), point(2, 2))?;
    let b = cabochon_lapidary::Rect::new(point(4, 4), point(5, 5))?;
    let excessive = Damage {
        regions: [a, b].repeat(32_769),
    };
    verify_true!(
        surface
            .redraw(&scene, &excessive, &request.mapping)
            .is_err()
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}
