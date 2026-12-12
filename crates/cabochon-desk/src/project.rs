//! Compose a project snapshot and validate user operations before dispatch.
use std::sync::Arc;

use cabochon_currency::{Balance, Definition, Minor, Parent};
use cabochon_enfilade::{Revision, Token};
use cabochon_lapidary::scene::Scene;
use cabochon_runtime::Access;
use cabochon_store::{Decision, LocalStore, Project, fresh};
use serde::Serialize;

use crate::{
    DeskError,
    placement::{Placement, document, source},
    route::Route,
};

/// Commands shared between the application and unattended exercise.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Action {
    /// Create the initial GBP amount.
    Create,
    /// Embed the euro presentation in a new document.
    Insert,
    /// Select an existing view.
    Select,
    /// Update the source amount.
    Save,
}

/// The serialized inspector is also the direct exercise's result.
#[derive(Serialize)]
pub(crate) struct Inspector {
    /// Provider and selector metadata are discovered afresh.
    pub provider: String,
    /// Selector signatures, roles and names in deterministic order.
    pub selectors: std::collections::BTreeMap<&'static str, String>,
    /// Available presentation keys.
    pub views: Vec<String>,
    /// Access ceiling for this session.
    pub access: &'static str,
    /// Semantic identifier independent of current presentation.
    pub source: String,
    /// Current committed amount revision.
    pub revision: Option<String>,
    /// Container identity, only after insertion.
    pub document: Option<String>,
    /// Current placement identity and presentation.
    pub placement: Option<String>,
    /// Selected presentation key.
    pub view: String,
    /// Latest projected text.
    pub amount: Option<String>,
}

/// Immutable content and matching inspection data.
pub(crate) struct Page {
    /// Optional because the user may not yet have created the source.
    pub scene: Option<Arc<Scene>>,
    /// Corresponding metadata.
    pub inspector: Inspector,
    /// Source edit token.
    pub balance: Option<Balance>,
}

/// An exclusive project and its user-selected provider.
pub(crate) struct Desk {
    /// No ambient paths after construction.
    pub store: LocalStore,
    /// Absent while the provider is disabled.
    pub definition: Option<Definition>,
    /// Explicit user constraint applies to both source and container.
    pub read_only: bool,
}

/// Select the exercise's base view until a placement overrides it.
fn preferred(definition: &Definition) -> Result<&str, DeskError> {
    definition
        .views()
        .find(|v| *v == "sterling")
        .or_else(|| definition.views().next())
        .ok_or(DeskError::Provider)
}

impl Desk {
    /// Resolve one pinned snapshot for the whole frame.
    pub fn page(&self) -> Result<Page, DeskError> {
        let definition = self.definition.as_ref().ok_or(DeskError::Provider)?;
        let project = self.store.snapshot()?;
        let placement = Placement::load(&project)?;
        let route = Route::new(definition, Access::Read, self.read_only)?;
        let selected = placement
            .as_ref()
            .map_or(preferred(definition)?, |p| &p.view);
        let balance = project
            .head(source()?)
            .map(|_| route.read(&project))
            .transpose()?;
        let (scene, amount) = match balance {
            Some(b) => {
                let cell = definition.scene(selected, b.amount)?;
                let scene = match &placement {
                    Some(container) => container.compose(cell)?,
                    None => cell,
                };
                (
                    Some(Arc::new(scene)),
                    Some(definition.format(selected, b.amount)?),
                )
            }
            None if placement.is_some() => return Err(DeskError::Missing),
            None => (None, None),
        };
        let container = document()?;
        let [read, _] = definition.declarations();
        let inspector = Inspector {
            provider: read.provider.as_ref().to_owned(),
            selectors: route.selectors(),
            views: definition.views().map(str::to_owned).collect(),
            access: if self.read_only {
                "read"
            } else {
                "read, write"
            },
            source: hex::encode(source()?.to_bytes()),
            revision: balance.map(|b| hex::encode(b.revision.to_bytes())),
            document: placement
                .as_ref()
                .map(|_| hex::encode(container.to_bytes())),
            placement: placement.as_ref().map(|p| hex::encode(p.id)),
            view: selected.to_owned(),
            amount,
        };
        Ok(Page {
            scene,
            inspector,
            balance,
        })
    }

    /// Separate source changes from document publication.
    pub fn apply(
        &mut self,
        action: Action,
        fields: &Fields,
        prior: &Page,
    ) -> Result<(), DeskError> {
        let definition = self.definition.as_ref().ok_or(DeskError::Provider)?;
        match action {
            Action::Create => {
                definition.format(&prior.inspector.view, Minor(1250))?;
                let balance = Balance {
                    amount: Minor(1250),
                    revision: Revision::from_bytes([2; 16])?,
                };
                Route::new(definition, Access::Write, self.read_only)?.change(
                    &mut self.store,
                    Parent::Create(vec![0, 255]),
                    balance,
                )
            }
            Action::Save => {
                let amount = Minor(fields.minor.parse().map_err(|_| DeskError::Amount)?);
                definition.format(&prior.inspector.view, amount)?;
                let revision = fields
                    .expected
                    .or_else(|| prior.balance.map(|b| b.revision))
                    .ok_or(DeskError::Missing)?;
                let next = Balance {
                    amount,
                    revision: fresh()?,
                };
                Route::new(definition, Access::Write, self.read_only)?.change(
                    &mut self.store,
                    Parent::Replace(revision),
                    next,
                )
            }
            Action::Insert | Action::Select => self.place(&fields.view, action == Action::Insert),
        }
    }

    /// Revalidate placement against the pinned source before publishing.
    fn place(&mut self, view: &str, insert: bool) -> Result<(), DeskError> {
        let definition = self.definition.as_ref().ok_or(DeskError::Provider)?;
        if self.read_only {
            return Err(DeskError::ReadOnly);
        }
        let snapshot = self.store.snapshot()?;
        let batch = select(definition, &snapshot, view, insert)?;
        confirmed(self.store.commit(&batch, || !self.read_only)?)
    }
}

/// Both durable operations require a positive decision before updating the UI.
pub(crate) const fn confirmed(decision: Decision) -> Result<(), DeskError> {
    match decision {
        Decision::Committed => Ok(()),
        Decision::Aborted => Err(DeskError::ReadOnly),
    }
}

/// Projection must be available before changing the containing document.
fn select(
    definition: &Definition,
    snapshot: &Project,
    view: &str,
    insert: bool,
) -> Result<cabochon_store::Batch, DeskError> {
    let current = Route::new(definition, Access::Read, true)?.read(snapshot)?;
    definition.format(view, current.amount)?;
    Placement::select(snapshot, view, insert)
}

/// The inspector keeps unfinished input separate from stored values.
pub(crate) struct Fields {
    /// Signed decimal minor units.
    pub minor: String,
    /// Desired presentation.
    pub view: String,
    /// Optional optimistic token for an unattended edit.
    pub expected: Option<Revision>,
}
