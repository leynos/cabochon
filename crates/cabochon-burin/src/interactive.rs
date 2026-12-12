//! Transactional software display updates confined to snapped physical damage.

use std::ops::Range;

use cabochon_lapidary::{Damage, DeviceMapping, PixelRect, ResolvedScene, damage};

use crate::{RasterRequest, RenderError, WorkstationKind, backend::vello, image::PIXELS};

/// Device writes as half-open row-major pixel intervals.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FrameReport {
    /// Actual destination ranges, including clearing transparent areas.
    pub writes: Vec<Range<usize>>,
}

/// In-memory display surface with an independent last successful snapshot.
pub struct InteractiveSurface {
    /// Committed pixels in premultiplied native RGBA byte order.
    pixels: Vec<u32>,
    /// Viewport width.
    width: u16,
    /// Viewport height.
    height: u16,
    /// The basis for computing damage when the caller supplies only hints.
    previous: Option<(DeviceMapping, ResolvedScene)>,
}

/// The interactive target cannot allocate this much frame or clip data.
const fn limit() -> RenderError {
    RenderError::ResourceLimit {
        workstation: WorkstationKind::Interactive,
        node: None,
    }
}

impl InteractiveSurface {
    /// Allocate a transparent surface. For example, a 32 by 16 viewport
    /// initially has 512 transparent pixels.
    ///
    /// # Errors
    ///
    /// Reject an empty viewport or one exceeding the raster pixel budget.
    pub fn new(width: u16, height: u16) -> Result<Self, RenderError> {
        let count = u32::from(width) * u32::from(height);
        if !(1..=PIXELS).contains(&count) {
            return Err(limit());
        }
        Ok(Self {
            pixels: vec![0; usize::try_from(count).map_err(|_| limit())?],
            width,
            height,
            previous: None,
        })
    }

    /// Read committed pixels, e.g. to upload one reported span.
    #[must_use]
    pub fn pixels(&self) -> &[u32] { &self.pixels }

    /// Stream premultiplied RGBA samples, e.g. for a portable frame dump.
    pub fn rgba(&self) -> impl Iterator<Item = [u8; 4]> + '_ {
        self.pixels.iter().copied().map(vello::rgba)
    }

    /// Apply a scene edit, for example a colour change with empty additional
    /// damage. A new mapping invalidates the whole surface.
    ///
    /// # Errors
    ///
    /// Reject excess damage or a failed draw while preserving the last frame.
    pub fn redraw(
        &mut self,
        scene: &ResolvedScene,
        extra: &Damage,
        mapping: &DeviceMapping,
    ) -> Result<FrameReport, RenderError> {
        crate::observe::observe(WorkstationKind::Interactive, || {
            let regions = self.regions(scene, extra, *mapping)?;
            if regions.is_empty() {
                self.previous = Some((*mapping, scene.clone()));
                return Ok(FrameReport::default());
            }
            let request = RasterRequest {
                width: self.width,
                height: self.height,
                mapping: *mapping,
            };
            let report = FrameReport::plan(&regions, self.width)?;
            let frame = vello::paint(scene, request, WorkstationKind::Interactive, &regions)?;
            let mut sink = FrameSink(&mut self.pixels);
            sink.publish(&frame, &report)?;
            self.previous = Some((*mapping, scene.clone()));
            Ok(report)
        })
    }

    /// Bound both the clip path and total scratch-to-display copy work.
    fn regions(
        &self,
        scene: &ResolvedScene,
        extra: &Damage,
        mapping: DeviceMapping,
    ) -> Result<Vec<PixelRect>, RenderError> {
        let viewport = PixelRect {
            left: 0,
            top: 0,
            right: i64::from(self.width),
            bottom: i64::from(self.height),
        };
        let Some((prior, old)) = &self.previous else {
            return Ok(vec![viewport]);
        };
        if *prior != mapping {
            return Ok(vec![viewport]);
        }
        let changed = damage(old, scene);
        let mut rectangles = Vec::new();
        let mut remaining = i64::from(PIXELS) * 8;
        for rect in changed.regions.iter().chain(&extra.regions) {
            let projected = mapping.snap_out(*rect).dilated_by_one();
            let Some(area) = intersection(projected, viewport) else {
                continue;
            };
            if rectangles.last() == Some(&area) {
                continue;
            }
            remaining -= (area.right - area.left) * (area.bottom - area.top);
            if remaining < 0 || rectangles.len() >= 65_536 {
                return Err(limit());
            }
            rectangles.push(area);
        }
        Ok(rectangles)
    }
}

/// Clip to positive dimensions before calculating any linear index.
fn intersection(a: PixelRect, b: PixelRect) -> Option<PixelRect> {
    let region = PixelRect {
        left: a.left.max(b.left),
        right: a.right.min(b.right),
        top: a.top.max(b.top),
        bottom: a.bottom.min(b.bottom),
    };
    (region.left < region.right && region.top < region.bottom).then_some(region)
}

impl FrameReport {
    /// Validate all row offsets before touching the committed frame.
    fn plan(regions: &[PixelRect], width: u16) -> Result<Self, RenderError> {
        let mut writes = Vec::new();
        for region in regions {
            let rows = usize::try_from(region.bottom - region.top).map_err(|_| limit())?;
            if writes.len() + rows > 262_144 {
                return Err(limit());
            }
            for y in region.top..region.bottom {
                let base = y * i64::from(width);
                let start = usize::try_from(base + region.left).map_err(|_| limit())?;
                let end = usize::try_from(base + region.right).map_err(|_| limit())?;
                writes.push(start..end);
            }
        }
        writes.sort_unstable_by_key(|span| span.start);
        let mut merged: Vec<Range<usize>> = Vec::new();
        for span in writes {
            if let Some(prior) = merged.last_mut()
                && prior.end > span.start
            {
                prior.end = prior.end.max(span.end);
            } else {
                merged.push(span);
            }
        }
        Ok(Self { writes: merged })
    }
}

/// Sole writer to the committed display buffer.
struct FrameSink<'a>(&'a mut [u32]);

impl FrameSink<'_> {
    /// Stage references to disjoint spans, then copy only those spans.
    fn publish(&mut self, frame: &vello::Frame, report: &FrameReport) -> Result<(), RenderError> {
        let mut cursor = 0;
        let mut remaining = &mut *self.0;
        let mut updates = Vec::with_capacity(report.writes.len());
        for span in &report.writes {
            let delta = span.start.checked_sub(cursor).ok_or_else(limit)?;
            let tail = remaining.get_mut(delta..).ok_or_else(limit)?;
            let (dest, rest) = tail.split_at_mut_checked(span.len()).ok_or_else(limit)?;
            updates.push((dest, frame.samples(span.clone()).ok_or_else(limit)?));
            remaining = rest;
            cursor = span.end;
        }
        for (dest, source) in updates {
            for (pixel, sample) in dest.iter_mut().zip(source) {
                *pixel = sample;
            }
        }
        Ok(())
    }
}
