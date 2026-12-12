//! One shared physical page for keyboard viewing, tagged PDF and accessible inspection.
use cabochon_burin::{AccessibilityWorkstation, ParleyTextLayout, PdfWorkstation, Workstation};
use cabochon_lapidary::{
    Emu,
    Point,
    Rect,
    resolve,
    scene::{
        Colour,
        FontRequest,
        ImageId,
        ImageNode,
        ImageResource,
        LanguageTag,
        LayerId,
        Node,
        NodeId,
        Scene,
        Size,
        TextDirection,
        TextNode,
        TextRun,
    },
};
use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::{Error, Result};

/// The presentation has a 24-pixel margin and fixed physical page.
struct Page {
    /// The same retained nodes are sent to every device.
    scene: Scene,
    /// Next available baseline.
    y: i32,
    /// Monotonic within the page.
    next: u32,
}

/// Exact physical measure for logical pixels at 96 dpi.
fn px(n: i32) -> Emu { Emu::from(n * 9525) }

/// Preserve geometry errors at the page boundary.
fn rectangle(x: i32, y: i32, w: i32, h: i32) -> Result<Rect> {
    Rect::new(
        Point { x: px(x), y: px(y) },
        Point {
            x: px(x + w),
            y: px(y + h),
        },
    )
    .map_err(|_| Error::Bounds)
}

impl Page {
    /// Reject overflow before handing a partial page to the device.
    const fn allocate(&mut self, height: i32) -> Result<NodeId> {
        self.y += height;
        if self.y > 936 {
            return Err(Error::Bounds);
        }
        self.next += 1;
        Ok(NodeId(self.next))
    }

    /// Wrap extended runs without cutting a UTF-8 sequence.
    fn text(&mut self, text: &str, size: i32) -> Result<()> {
        let width = if size > 16 { 32 } else { 60 };
        for line in text.lines() {
            if line.is_empty() {
                self.allocate(20)?;
                continue;
            }
            self.wrap(line, width, size)?;
        }
        Ok(())
    }

    /// Wrap a non-empty paragraph at a scalar boundary.
    fn wrap(&mut self, line: &str, width: usize, size: i32) -> Result<()> {
        let mut chars = line.chars().peekable();
        while chars.peek().is_some() {
            let row: String = chars.by_ref().take(width).collect();
            self.line(row, size)?;
        }
        Ok(())
    }

    /// Place a run with an explicit baseline in reading order.
    fn line(&mut self, text: String, size: i32) -> Result<()> {
        let id = self.allocate(size + 7)?;
        self.scene.root.children.push(Node::Text(TextNode {
            id,
            layer: LayerId(0),
            origin: Point {
                x: px(24),
                y: px(self.y),
            },
            annotation: None,
            run: TextRun {
                text,
                font: FontRequest {
                    family: "Noto Sans".into(),
                    size: px(size),
                },
                direction: TextDirection::Ltr,
                language: LanguageTag("en-GB".into()),
                colour: Colour {
                    red: 4200,
                    green: 10400,
                    blue: 16640,
                    alpha: u16::MAX,
                },
            },
        }));
        Ok(())
    }

    /// Encode canonical straight-alpha rows once for both devices.
    fn image(&mut self, source: &Value, width: i32) -> Result<()> {
        let rows: Vec<Vec<[u8; 4]>> =
            serde_json::from_value(source.clone()).map_err(|_| Error::Invalid)?;
        let w =
            i32::try_from(rows.first().ok_or(Error::Invalid)?.len()).map_err(|_| Error::Bounds)?;
        let h = i32::try_from(rows.len()).map_err(|_| Error::Bounds)?;
        let scale = width.checked_div(w).ok_or(Error::Bounds)?.clamp(1, 24);
        let top = self.y + 8;
        let id = self.allocate(h * scale + 8)?;
        let pixels = [w.unsigned_abs(), h.unsigned_abs()];
        let png = encode(pixels, rows)?;
        let image = ImageId(id.0);
        self.scene.images.insert(
            image,
            ImageResource {
                pixels,
                digest: Sha256::digest(&png).into(),
                png,
                intrinsic: Size {
                    width: px(w),
                    height: px(h),
                },
            },
        );
        self.scene.root.children.push(Node::Image(ImageNode {
            id,
            layer: LayerId(0),
            image,
            bounds: rectangle(24, top, w * scale, h * scale)?,
        }));
        Ok(())
    }

    /// Typed presentations are produced by the linked source provider.
    fn render(&mut self, value: &Value, width: i32) -> Result<()> {
        if let Some(text) = value.as_str() {
            return self.text(text, 15);
        }
        if value.is_array() {
            return self.image(value, width);
        }
        if let Some(rows) = value.get("rows").and_then(Value::as_array) {
            return self.table(value, rows);
        }
        self.diagram(value)
    }

    /// Put column names above cells in their declared order.
    fn table(&mut self, value: &Value, rows: &[Value]) -> Result<()> {
        let columns = value
            .get("columns")
            .and_then(Value::as_array)
            .ok_or(Error::Invalid)?;
        let names = columns
            .iter()
            .filter_map(|c| c.get("name")?.as_str())
            .collect::<Vec<_>>();
        self.text(&names.join("  |  "), 16)?;
        for row in rows {
            let cells = row
                .as_array()
                .ok_or(Error::Invalid)?
                .iter()
                .map(Value::to_string)
                .collect::<Vec<_>>();
            self.text(&cells.join("  |  "), 14)?;
        }
        Ok(())
    }

    /// Display directed adjacency with numeric labels or the repair location.
    fn diagram(&mut self, value: &Value) -> Result<()> {
        if let Some(message) = value.get("error").and_then(Value::as_str) {
            let line = value.get("line").ok_or(Error::Invalid)?;
            let column = value.get("column").ok_or(Error::Invalid)?;
            return self.text(&format!("Line {line}, column {column} — {message}"), 15);
        }
        for edge in value
            .get("edges")
            .and_then(Value::as_array)
            .ok_or(Error::Invalid)?
        {
            let pair = edge.as_array().ok_or(Error::Invalid)?;
            let names = pair.iter().map(vertex).collect::<Result<Vec<_>>>()?;
            self.text(&names.join("  -->  "), 16)?;
        }
        Ok(())
    }

    /// Include placement state even when its provider cannot render.
    fn note(&mut self, report: &Value) -> Result<()> {
        let title = report
            .pointer("/note/location/title")
            .and_then(Value::as_str)
            .ok_or(Error::Invalid)?;
        self.text(title, 24)?;
        self.text(
            report
                .pointer("/note/text")
                .and_then(Value::as_str)
                .ok_or(Error::Invalid)?,
            15,
        )?;
        let embeds = report
            .pointer("/note/embeds")
            .and_then(Value::as_array)
            .ok_or(Error::Invalid)?;
        let views = report
            .get("views")
            .and_then(Value::as_array)
            .ok_or(Error::Invalid)?;
        for (placement, view) in embeds.iter().zip(views) {
            let state = view
                .get("state")
                .and_then(Value::as_str)
                .ok_or(Error::Invalid)?;
            let intent = placement
                .get("view")
                .and_then(Value::as_str)
                .ok_or(Error::Invalid)?;
            self.text(&format!("{intent} · {state}"), 13)?;
            if let Some(value) = view.get("value") {
                let width = placement
                    .get("width")
                    .and_then(Value::as_i64)
                    .and_then(|w| i32::try_from(w).ok())
                    .ok_or(Error::Invalid)?;
                self.render(value, width)?;
            }
        }
        Ok(())
    }
}

/// A missing numeric label leaves just the stable diagram name.
fn vertex(value: &Value) -> Result<String> {
    let name = value.get(0).and_then(Value::as_str).ok_or(Error::Invalid)?;
    Ok(value
        .get(1)
        .and_then(Value::as_i64)
        .map_or_else(|| name.into(), |n| format!("{name} [{n}]")))
}

/// Store the PNG with the dimensions declared by the validated provider.
fn encode([width, height]: [u32; 2], rows: Vec<Vec<[u8; 4]>>) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    let mut encoder = png::Encoder::new(&mut bytes, width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let pixels: Vec<u8> = rows.into_iter().flatten().flatten().collect();
    let mut writer = encoder.write_header().map_err(|_| Error::Presentation)?;
    writer
        .write_image_data(&pixels)
        .map_err(|_| Error::Presentation)?;
    writer.finish().map_err(|_| Error::Presentation)?;
    Ok(bytes)
}

/// Reject content exceeding one page instead of dropping trailing placements.
pub fn scene(report: &Value) -> Result<Scene> {
    let mut page = Page {
        scene: Scene::blank(rectangle(0, 0, 720, 960)?),
        y: 16,
        next: 0,
    };
    if let Some(editor) = report.get("editor").and_then(Value::as_str) {
        page.text(editor, 24)?;
        page.render(report.get("value").ok_or(Error::Invalid)?, 320)?;
    } else {
        page.note(report)?;
    }
    Ok(page.scene)
}

/// Both export adapters share the same font configuration and resolved page.
pub fn export(report: &Value, accessible: bool) -> Result<Vec<u8>> {
    let layout = text_layout()?;
    let page = resolve(&scene(report)?, &layout).map_err(|_| Error::Presentation)?;
    if accessible {
        AccessibilityWorkstation.render(&page, &())
    } else {
        PdfWorkstation.render(&page, &())
    }
    .map_err(|_| Error::Presentation)
}

/// Keep the document, formula panel and exported page on the same bundled face.
pub(super) fn text_layout() -> Result<ParleyTextLayout> {
    ParleyTextLayout::new(vec![cabochon_fonts::LATIN.into()]).map_err(|_| Error::Presentation)
}
