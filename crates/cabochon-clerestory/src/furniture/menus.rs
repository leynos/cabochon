//! Menu triggers and items share command names, shortcuts and enabled state.

use cabochon_escutcheon::Menu;

use super::{
    Furniture,
    Pass,
    paint::{GROUND, HIGH, INK, LINE, PINE, TextStyle, WHITE},
};
use crate::{AccessibleNode, Element, Input, Overlay, Role, SessionError, layout::Bounds};

impl Furniture<'_> {
    /// Keep closed items in the semantic tree without a hit rectangle.
    pub(super) fn menus(
        &self,
        pass: &mut Pass,
        window: Bounds,
    ) -> Result<AccessibleNode, SessionError> {
        let bar = Bounds { h: 29, ..window };
        pass.paint.fill(bar, GROUND)?;
        let mut node = AccessibleNode::new(
            Role::MenuBar,
            self.layout.label(&self.window.panel.title)?,
            Some(bar.rect()?),
        );
        let menus = self
            .layout
            .bundle
            .declarations
            .menus
            .get(&self.window.menu)
            .ok_or(SessionError::Unknown)?;
        let mut offset = 8;
        for (i, menu) in menus.iter().enumerate() {
            let label = self.layout.label(&menu.label)?;
            let w = self.layout.width(&label)? + 24;
            let x = if self.rtl() {
                window.w - offset - w
            } else {
                offset
            };
            let bounds = Bounds { x, w, ..bar };
            let mut trigger = AccessibleNode::new(Role::Menu, label, Some(bounds.rect()?));
            trigger.action = Some(Input::Menu(i));
            pass.paint
                .text(&self.layout, &trigger.name, TextStyle::at(bounds, 12, INK)?)?;
            trigger.children = self.items(pass, (i, menu), bounds)?;
            node.children.push(trigger);
            offset += w;
        }
        Ok(node)
    }

    /// Lay out shortcuts beside their localized labels.
    fn items(
        &self,
        pass: &mut Pass,
        menu: (usize, &Menu),
        trigger: Bounds,
    ) -> Result<Vec<AccessibleNode>, SessionError> {
        let open = self.nav.overlay == Some(Overlay::Menu(menu.0));
        let mut rows = Vec::new();
        let mut width = 192;
        for id in &menu.1.items {
            let label = self.layout.command(id)?;
            let chord = self
                .layout
                .bundle
                .declarations
                .commands
                .get(id)
                .and_then(|spec| spec.shortcuts.first())
                .map(ToString::to_string)
                .unwrap_or_default();
            let text = if chord.is_empty() {
                label.clone()
            } else {
                format!("{label}    {chord}")
            };
            width = width.max(self.layout.width(&text)? + 52);
            rows.push((id, label, text));
        }
        let x = if self.rtl() {
            trigger.x + trigger.w - width
        } else {
            trigger.x
        };
        let mut result = Vec::new();
        for (index, (id, label, text)) in rows.into_iter().enumerate() {
            let y = 29 + 30 * i64::try_from(index).map_err(|_| SessionError::Layout)?;
            let b = Bounds {
                x,
                y,
                w: width,
                h: 30,
            };
            let mut item =
                AccessibleNode::new(Role::MenuItem, label, open.then(|| b.rect()).transpose()?);
            item.enabled = (self.enabled)(id);
            item.bind(Element::Item(menu.0, index), self.nav.focus.as_ref());
            if open {
                self.row(pass, (&item, &text, id), b)?;
            }
            result.push(item);
        }
        Ok(result)
    }

    /// Draw a selected row with high contrast.
    fn row(
        &self,
        pass: &mut Pass,
        row: (&AccessibleNode, &str, &cabochon_escutcheon::CommandId),
        bounds: Bounds,
    ) -> Result<(), SessionError> {
        let (node, text, id) = row;
        let (fill, ink) = match (node.focused, node.enabled) {
            (true, _) => (PINE, WHITE),
            (_, false) => (HIGH, LINE),
            _ => (HIGH, INK),
        };
        pass.paint.fill(bounds, fill)?;
        let bundle = self.layout.bundle;
        let icon = bundle
            .declarations
            .commands
            .get(id)
            .and_then(|cmd| cmd.icon.as_ref())
            .and_then(|key| bundle.icons.get(key));
        if let Some(glyph) = icon {
            let x = if self.rtl() {
                bounds.x + bounds.w - 24
            } else {
                bounds.x + 8
            };
            pass.paint
                .icon(glyph, crate::layout::point(x, bounds.y + 7)?, ink)?;
        }
        let inset = if self.rtl() { 12 } else { 32 };
        pass.paint
            .text(&self.layout, text, TextStyle::at(bounds, inset, ink)?)
    }
}
