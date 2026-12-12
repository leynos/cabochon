//! Edit a small sRGB canvas, retaining every pixel and its alpha channel.
use serde::Deserialize;
use serde_json::{Value, json};

use super::{Error, Projection, Provider, Result, decode};

inventory::submit! {Provider{name:"cabochon.paint",project}}

/// A brush replaces exactly one RGBA sample.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Brush {
    /// Horizontal offset from the left.
    x: usize,
    /// Vertical offset from the top.
    y: usize,
    /// Straight alpha colour.
    rgba: [u8; 4],
}

/// Retain rows in display order for presentation and undo.
fn project(source: Value, change: Option<Value>) -> Result<Projection> {
    let mut rows: Vec<Vec<[u8; 4]>> = decode(source)?;
    let width = rows.first().ok_or(Error::Bounds)?.len();
    let bounded = (1..=64).contains(&width) && rows.len() <= 64;
    if !bounded || rows.iter().any(|row| row.len() != width) {
        return Err(Error::Bounds);
    }
    if let Some(request) = change {
        let brush: Brush = decode(request)?;
        *rows
            .get_mut(brush.y)
            .and_then(|row| row.get_mut(brush.x))
            .ok_or(Error::Bounds)? = brush.rgba;
    }
    let summary = format!("{width} × {} px", rows.len());
    let body = json!(rows);
    Ok(Projection {
        full: body.clone(),
        body,
        summary,
    })
}
