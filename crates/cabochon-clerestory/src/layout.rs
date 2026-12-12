//! Measure Escutcheon controls before placement in logical reference pixels.

use cabochon_escutcheon::{
    Align,
    CommandId,
    Control,
    ControlKind,
    Localizer,
    MessageArgs,
    ResourceBundle,
    StringKey,
};
use cabochon_lapidary::{
    Emu,
    Point,
    Rect,
    TextLayout,
    scene::{Colour, FontRequest, LanguageTag, TextDirection, TextRun},
};

use crate::{Availability, Element, Role, SessionError};

/// Integral logical extent. Clamp nested flow at the layout boundary.
#[derive(Debug, Clone, Copy, Default, Eq, PartialEq)]
pub(crate) struct Bounds {
    /// Leading horizontal coordinate.
    pub x: i64,
    /// Top edge.
    pub y: i64,
    /// Logical width.
    pub w: i64,
    /// Logical height.
    pub h: i64,
}

impl Bounds {
    /// Convert an allocated box to half-open scene bounds.
    pub fn rect(self) -> Result<Rect, SessionError> {
        Rect::new(
            point(self.x, self.y)?,
            point(self.x + self.w, self.y + self.h)?,
        )
        .map_err(|_| SessionError::Layout)
    }

    /// Align a sized rectangle to a new start point.
    pub const fn at(self, x: i64, y: i64) -> Self { Self { x, y, ..self } }
}

/// Convert authored logical units to physical coordinates.
pub(crate) fn point(x: i64, y: i64) -> Result<Point, SessionError> {
    let convert = |v| Emu::from_reference_pixels(v).map_err(|_| SessionError::Layout);
    Ok(Point {
        x: convert(x)?,
        y: convert(y)?,
    })
}

/// A measured node, shared between paint and accessibility emission.
pub(crate) struct BoxNode {
    /// Semantic purpose.
    pub role: Role,
    /// Localized visible content.
    pub text: String,
    /// Accessible name.
    pub name: String,
    /// Interactive identity, if any.
    pub element: Option<Element>,
    /// Relative to the parent's top left.
    pub bounds: Bounds,
    /// Declared default action.
    pub primary: bool,
    /// Row alignment relative to its containing column.
    pub align: Align,
    /// Children in logical reading order.
    pub children: Vec<Self>,
}

/// Measurement and localization services for one frame.
pub(crate) struct Layout<'a> {
    /// Dynamic application values for document and status labels.
    pub dynamic: &'a dyn Fn(&StringKey) -> Option<String>,
    /// Compiled application.
    pub bundle: &'a ResourceBundle,
    /// Reused for final scene resolution.
    pub font: &'a dyn TextLayout,
}

impl Layout<'_> {
    /// Match shaping properties at measurement and drawing time.
    pub fn run(&self, text: String, colour: Colour) -> TextRun {
        TextRun {
            text,
            colour,
            direction: self.bundle.direction(),
            font: FontRequest {
                family: "Noto Sans".into(),
                size: Emu::from(14 * 9525),
            },
            language: LanguageTag("und".into()),
        }
    }

    /// Translate a referenced label.
    pub fn label(&self, key: &StringKey) -> Result<String, SessionError> {
        Ok(self.bundle.lookup(key, &MessageArgs::new())?.text)
    }

    /// Only document and status text can be rebound by the application.
    pub fn display(&self, key: &StringKey) -> Result<String, SessionError> {
        (self.dynamic)(key).map_or_else(|| self.label(key), Ok)
    }

    /// Built-in dialog labels are application-localizable too.
    pub fn command(&self, id: &CommandId) -> Result<String, SessionError> {
        self.bundle.declarations.commands.get(id).map_or_else(
            || self.label(&StringKey(id.0.replace('.', "-"))),
            |spec| self.label(&spec.label),
        )
    }

    /// Include overhanging ink as well as trailing advances.
    pub fn width(&self, text: &str) -> Result<i64, SessionError> {
        if text.is_empty() {
            return Ok(0);
        }
        let run = self.run(text.to_owned(), crate::furniture::INK);
        let result = self.font.layout(&run)?;
        let advance = result
            .caret_stops
            .iter()
            .map(|stop| stop.origin.x.to_emu())
            .max()
            .unwrap_or(0);
        let ink = result
            .ink_bounds
            .map_or(0, |b| b.max().x.to_emu() - b.min().x.to_emu().min(0));
        (advance.max(ink) + 9524)
            .checked_div(9525)
            .ok_or(SessionError::Layout)
    }

    /// Measure one panel, preserving interactive ordinal positions under hiding.
    pub fn panel(&self, root: &Control, scope: &Scope<'_>) -> Result<BoxNode, SessionError> {
        self.measure(root, scope, &mut 0)?
            .ok_or(SessionError::Layout)
    }

    /// Layout is bounded by Escutcheon's depth and node limits.
    fn measure(
        &self,
        control: &Control,
        scope: &Scope<'_>,
        index: &mut usize,
    ) -> Result<Option<BoxNode>, SessionError> {
        let mut node = self.leaf(control, scope, *index)?;
        if let Some(id) = &node.element {
            *index += 1;
            if (scope.state)(id) == Availability::Hidden {
                return Ok(None);
            }
        }
        for child in &control.children {
            if let Some(measured) = self.measure(child, scope, index)? {
                node.children.push(measured);
            }
        }
        node.flow(control, self.bundle.direction() == TextDirection::Rtl)?;
        Ok(Some(node))
    }

    /// Group labels reserve a separate heading line.
    fn leaf(
        &self,
        control: &Control,
        scope: &Scope<'_>,
        index: usize,
    ) -> Result<BoxNode, SessionError> {
        let kind = &control.kind;
        let (role, text) = match kind {
            ControlKind::Label(key) => (Role::Label, self.display(key)?),
            ControlKind::Button { command, .. } => (Role::Button, self.command(command)?),
            ControlKind::TextField(key) => (Role::TextInput, (scope.value)(key)),
            ControlKind::PropertyRow(key) => (Role::Panel, self.label(key)?),
            ControlKind::Separator => (Role::Separator, String::new()),
            _ => (Role::Panel, String::new()),
        };
        let element =
            matches!(role, Role::Button | Role::TextInput).then(|| (scope.identify)(index));
        let name = control
            .accessible
            .label
            .as_ref()
            .map(|k| self.label(k))
            .transpose()?
            .unwrap_or_else(|| text.clone());
        if element.is_some() && name.trim().is_empty() {
            return Err(SessionError::Layout);
        }
        let width = self.width(&text)?;
        let (w, h) = match kind {
            ControlKind::Button { .. } => ((width + 32).max(88), 36),
            ControlKind::TextField(_) => (208, 32),
            ControlKind::Column | ControlKind::Row(_) => (0, 0),
            ControlKind::Separator => (24, 1),
            _ => ((width + 4).max(8), 24),
        };
        let align = if let ControlKind::Row(align) = kind {
            *align
        } else {
            Align::Start
        };
        Ok(BoxNode {
            align,
            role,
            text,
            name,
            element,
            primary: matches!(kind, ControlKind::Button { default: true, .. }),
            bounds: Bounds {
                w,
                h,
                ..Bounds::default()
            },
            children: vec![],
        })
    }
}

/// Panel-specific control numbering, visibility and data bindings.
pub(crate) struct Scope<'a> {
    /// Generate an interactive identity from the resource ordinal.
    pub identify: &'a dyn Fn(usize) -> Element,
    /// Resolve display state.
    pub state: &'a dyn Fn(&Element) -> Availability,
    /// Inspector values, including provisional edits.
    pub value: &'a dyn Fn(&str) -> String,
}

impl BoxNode {
    /// Measure before assigning offsets so mirrored rows preserve source order.
    fn flow(&mut self, control: &Control, rtl: bool) -> Result<(), SessionError> {
        let horizontal = matches!(control.kind, ControlKind::Row(_));
        for node in &mut self.children {
            let b = &mut self.bounds;
            let child = &mut node.bounds;
            if horizontal {
                child.x = b.w + 8 * i64::from(b.w > 0);
                b.w = child.x + child.w;
                b.h = b.h.max(child.h);
            } else {
                child.y = b.h + 8 * i64::from(b.h > 0);
                b.h = child.y + child.h;
                b.w = b.w.max(child.w);
            }
        }
        if self.bounds.w.max(self.bounds.h) > 65536 {
            return Err(SessionError::Layout);
        }
        self.bounds.w = self.bounds.w.max(1);
        self.bounds.h = self.bounds.h.max(1);
        self.align(horizontal, rtl);
        Ok(())
    }

    /// Align each child box as a whole within its parent.
    fn align(&mut self, horizontal: bool, rtl: bool) {
        for child in &mut self.children {
            let remaining = self.bounds.w - child.bounds.w;
            match (horizontal, child.align) {
                (false, Align::End) => child.bounds.x = remaining,
                (false, Align::Centre) => child.bounds.x = remaining >> 1,
                _ => {}
            }
            if rtl {
                child.bounds.x = remaining - child.bounds.x;
            }
        }
    }
}
