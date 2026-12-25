//! Compare hit delivery with a scan of every region.

use std::collections::BTreeSet;

use cabochon_lapidary::{HitPath, Point, ResolvedScene};
use proptest::prelude::*;

use super::{
    oracle::Expected,
    resolve::{both, probes},
    scene::{before, scenes},
    tally::check,
};

/// Classes of coverage found while comparing one scene.
type Evidence = BTreeSet<&'static str>;

/// Record a class when a query demonstrates it.
fn record(evidence: &mut Evidence, class: &'static str, reached: bool) {
    if reached {
        evidence.insert(class);
    }
}

/// Check both public queries at one point.
fn compare(
    snapshot: &ResolvedScene,
    expected: &Expected,
    p: Point,
    evidence: &mut Evidence,
) -> Result<(), TestCaseError> {
    let enclosing = expected.hits.iter().rev().filter(|hit| hit.encloses(p));
    let (visible, removed): (Vec<_>, Vec<_>) = enclosing.partition(|hit| hit.crop.contains(p));
    let wanted: Vec<_> = visible
        .iter()
        .map(|hit| HitPath {
            path: hit.path.clone(),
            region: hit.region,
        })
        .collect();
    record(evidence, "overlap", wanted.len() > 1);
    record(evidence, "clipped", !removed.is_empty());
    record(evidence, "miss", wanted.is_empty());
    let topmost = wanted.first();
    record(
        evidence,
        "embedded",
        topmost.is_some_and(|hit| !hit.path.origins.is_empty()),
    );
    prop_assert_eq!(
        snapshot.hit_test(p),
        wanted.first().cloned(),
        "topmost region at {:?}",
        p
    );
    prop_assert_eq!(snapshot.hit_test_all(p), wanted, "all regions at {:?}", p);
    Ok(())
}

#[test]
fn hits_match_an_exhaustive_scan() {
    let minimums = [
        ("overlap", 20),
        ("clipped", 10),
        ("miss", 50),
        ("embedded", 3),
    ];
    check(
        &(scenes(), probes()),
        &minimums,
        |tally, (scene, queries)| {
            let (snapshot, expected) = both(&scene)?;
            let mut evidence = Evidence::default();
            // Vertices and their neighbours exercise the half-open edges.
            let edges = snapshot
                .hits()
                .iter()
                .flat_map(|hit| hit.contours.paths.iter().flatten().copied())
                .flat_map(|p| [Some(p), before(p)])
                .flatten();
            for p in edges.chain(queries) {
                compare(&snapshot, &expected, p, &mut evidence)?;
            }
            for (class, _) in minimums {
                tally.note(class, evidence.contains(class));
            }
            Ok(())
        },
    )
    .expect("hit property");
}
