//! Retain only successfully delivered frames as the baseline for damage.

use cabochon_lapidary::{Damage, DeviceMapping, Point, TextLayout, damage, resolve};

use super::{Application, Delivery, SessionError, Surface, route};
use crate::{furniture::Furniture, layout::Layout, shell::FrameUpdate};

impl Surface {
    /// Compare with the last delivered scene, including after failed presentation.
    pub(super) fn paint(
        &mut self,
        app: &impl Application,
        layout: &dyn TextLayout,
        host: &mut Delivery<'_>,
    ) -> Result<(), SessionError> {
        let Some(view) = &self.view else {
            return Ok(());
        };
        let window = host
            .bundle
            .declarations
            .windows
            .get(&self.key)
            .ok_or(SessionError::Unknown)?;
        let furniture = Furniture {
            layout: Layout {
                dynamic: &|key| app.label(self.id, key),
                bundle: host.bundle,
                font: layout,
            },
            window,
            nav: &self.nav,
            values: app.inspector(self.id).unwrap_or_default(),
            field: self.editor.as_ref().map(|e| &e.field),
            enabled: &|id| route::enabled(app, host.bundle, id),
        };
        let presentation = furniture.present(view, app)?;
        let scene = resolve(&presentation.scene, layout)?;
        let damage = match (&self.prior, &self.dirty) {
            (Some(prior), Some(extra)) => {
                let mut changes = damage(prior, &scene);
                changes.regions.extend_from_slice(&extra.regions);
                changes
            }
            _ => Damage {
                regions: vec![scene.media()],
            },
        };
        let mapping = DeviceMapping {
            origin: Point::ORIGIN,
            scale: view.scale,
        };
        let update = FrameUpdate {
            scene,
            damage,
            mapping,
            document: presentation.document,
            accessibility: presentation.tree,
            cursor: presentation.cursor,
        };
        host.shell.present(host.id, &update)?;
        self.document = Some(update.document);
        self.prior = Some(update.scene);
        self.dirty = Some(Damage::default());
        Ok(())
    }
}
