//! Selection-scoped discovery, explicit refresh and revision-bound results.
mod address;
mod authority;
mod expression;
mod history;
mod preview;
use std::collections::HashSet;

use address::{Address, Selection};
use authority::Rights;
use cabochon_enfilade::Revision;
use cabochon_store::{Batch, Decision, LocalStore, Project, fresh};
use expression::Formula;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::{
    Error,
    Result,
    wire::{self, Body, Key},
};

/// Persistent formula result provider.
const PROVIDER: &str = "cabochon.formula";

/// The trusted launcher supplies permitted source keys outside the request.
pub(super) struct Consent {
    /// Ephemeral object approvals.
    allowed: Vec<Key>,
    /// Exercise late withdrawal after evaluation.
    withdraw: bool,
}

impl Consent {
    /// A request can address at most two operands, plus a result.
    pub fn parse(args: impl Iterator<Item = std::ffi::OsString>) -> Result<Self> {
        let mut allowed = vec![];
        let mut withdraw = false;
        for raw in args.take(5) {
            let text = raw.into_string().map_err(|_| Error::Invalid)?;
            if text == "--withdraw" && !withdraw {
                withdraw = true;
            } else {
                allowed.push(Key::try_from(text)?);
            }
        }
        if allowed.len() > 3 {
            return Err(Error::Bounds);
        }
        Ok(Self { allowed, withdraw })
    }
}

/// Discovery is available only on a compatible point selection.
#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "lowercase", deny_unknown_fields)]
pub(super) enum Command {
    /// Ask for compatible actions, without exposing the selected value.
    Tools {
        /// Contextual host surface.
        host: Host,
        /// Source and semantic address.
        selection: Selection,
    },
    /// Persist the first result.
    Create {
        /// Expression and source addresses.
        formula: Definition,
    },
    /// Inspect freshness without writing.
    Status {
        /// Relationship identity.
        id: Key,
        /// Sources currently out of service.
        #[serde(default)]
        offline: Vec<Key>,
    },
    /// Recompute with an optimistic result token.
    Refresh {
        /// Relationship identity.
        id: Key,
        /// Visible relationship head.
        expected: String,
        /// Sources currently out of service.
        #[serde(default)]
        offline: Vec<Key>,
    },
}

/// The note host can select an embed. Focused hosts select only their own values.
#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum Host {
    /// Rich note and embedded selection.
    Notes,
    /// Focused spreadsheet selection.
    Frame,
    /// Flowchart element.
    Diagram,
    /// Monetary balance.
    Currency,
    /// Bitmap negative control.
    Paint,
}

impl Host {
    /// A bitmap and a mismatched focused editor cannot offer an arithmetic action.
    const fn accepts(&self, address: &Address) -> bool {
        matches!(
            (self, address),
            (Self::Notes, _)
                | (Self::Frame, Address::Cell { .. })
                | (Self::Diagram, Address::Vertex { .. })
                | (Self::Currency, Address::Balance)
        )
    }
}

/// An expression has one or two addressed arguments in source order.
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Definition {
    /// Restricted checked expression.
    pub(super) expression: String,
    /// Durable source identities and arguments.
    sources: Vec<Selection>,
}

/// Only a successful decision replaces this cache.
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Relationship {
    /// Retain the complete dependency description.
    formula: Definition,
    /// Heads observed by the last successful evaluation.
    revisions: Vec<String>,
    /// Exact result, in minor units for currency.
    result: i64,
}

/// A detached candidate with the exact publication prerequisites.
struct Candidate {
    /// One per selected operand.
    heads: Vec<Revision>,
    /// Checked result.
    result: i64,
    /// Retain handles until the publication boundary.
    rights: Rights,
}

impl Definition {
    /// Derive a panel caption only when each selector applies to the current host.
    pub fn caption(&self, p: &Project, consent: &Consent, host: &Host) -> Option<String> {
        if !(1..=2).contains(&self.sources.len()) {
            return None;
        }
        self.unit().ok()?;
        let mut labels = Vec::new();
        for selection in &self.sources {
            let probe = tools(p, consent, host, selection.clone());
            labels.push(selection.label(probe.pointer("/tools/0/selector")?.as_str()?));
        }
        Some(labels.join(" · "))
    }

    /// Unit checking happens before evaluation, independently of magnitude.
    fn unit(&self) -> Result<&'static str> {
        let balances = self
            .sources
            .iter()
            .filter(|s| matches!(s.address, Address::Balance))
            .count();
        if balances == 0 {
            return Ok("integer");
        }
        if balances == self.sources.len() {
            return Ok("GBP hundredths");
        }
        Err(Error::Invalid)
    }

    /// Never invoke a decoder with only a declaration or an object identifier.
    fn evaluate(&self, p: &Project, consent: &Consent) -> Result<Candidate> {
        let operation = Formula::parse(&self.expression, self.sources.len())?;
        self.unit()?;
        let rights = Rights::new(p, &self.sources, &consent.allowed)?;
        let mut heads = vec![];
        let mut values = vec![];
        for (index, source) in self.sources.iter().enumerate() {
            let head = p.head(source.id.0).ok_or(Error::Missing)?;
            heads.push(head);
            values.push(rights.read(p, index, (source, head))?);
        }
        let result = operation.apply(&values)?;
        Ok(Candidate {
            heads,
            result,
            rights,
        })
    }
}

/// Discover by signature and actual addressability, without leaking operand data.
fn tools(p: &Project, consent: &Consent, host: &Host, selection: Selection) -> Value {
    let Some((provider, selector)) = selection.method() else {
        return json!({"tools":[]});
    };
    if !host.accepts(&selection.address) {
        return json!({"tools":[]});
    }
    let probe = Definition {
        expression: "a".into(),
        sources: vec![selection],
    };
    if probe.evaluate(p, consent).is_err() {
        return json!({"tools":[]});
    }
    json!({"tools":[{"name":"Formula","provider":provider,"selector":selector}]})
}

/// The publication read set includes each distinct object exactly once.
fn batch(
    id: Key,
    parent: Option<Revision>,
    item: &Relationship,
    heads: &[Revision],
) -> Result<Batch> {
    let mut seen = HashSet::new();
    let dependencies: Vec<_> = item
        .formula
        .sources
        .iter()
        .zip(heads)
        .filter(|(s, _)| seen.insert(s.id))
        .map(|(s, r)| (s.id.0, *r))
        .collect();
    let links = dependencies.iter().map(|(key, _)| *key).collect();
    let edit = Body {
        provider: PROVIDER,
        links,
        content: item,
    }
    .edit(id, parent)?;
    Ok(dependencies
        .into_iter()
        .fold(Batch::new(vec![edit]), |tx, (key, revision)| {
            tx.requiring(key, revision)
        }))
}

impl Candidate {
    /// The store checks the entire read set and invokes the policy after preparation.
    fn publish(
        mut self,
        store: &mut LocalStore,
        formula: Definition,
        output: (Key, Option<Revision>, bool),
    ) -> Result<Value> {
        let (id, parent, withdraw) = output;
        let revisions = self.heads.iter().copied().map(wire::token).collect();
        let item = Relationship {
            formula,
            revisions,
            result: self.result,
        };
        self.rights.begin(id)?;
        let change = batch(id, parent, &item, &self.heads)?;
        let decision = store.commit(&change, || {
            if withdraw {
                self.rights.revoke();
            }
            self.rights.valid()
        })?;
        if decision == Decision::Aborted {
            return Ok(json!({"state":"denied"}));
        }
        let head = store.snapshot()?.head(id.0).ok_or(Error::Missing)?;
        Ok(
            json!({"id":id,"revision":wire::token(head),"state":"current","transition":["refreshing","current"],"value":item.result,"unit":item.formula.unit()?}),
        )
    }
}

impl Relationship {
    /// Do not reveal cache data or provider status to a denied observer.
    fn preflight(&self, consent: &Consent, offline: &[Key]) -> Result<()> {
        if self
            .formula
            .sources
            .iter()
            .any(|s| !consent.allowed.contains(&s.id))
        {
            return Err(Error::Denied);
        }
        if self.formula.sources.iter().any(|s| offline.contains(&s.id)) {
            return Err(Error::Missing);
        }
        Ok(())
    }

    /// Recompute before exposing a cache imported from another project.
    fn observe(&self, p: &Project, revision: Revision, candidate: &Candidate) -> Result<Value> {
        candidate.rights.check()?;
        let current = candidate
            .heads
            .iter()
            .copied()
            .map(wire::token)
            .eq(self.revisions.iter().cloned());
        if !current {
            return self.stale(p, revision, &candidate.rights);
        }
        if self.result != candidate.result {
            return Err(Error::Invalid);
        }
        Ok(
            json!({"state":"current","revision":wire::token(revision),"value":self.result,"unit":self.formula.unit()?}),
        )
    }
}

/// Resolve on every invocation so restart cannot reinstate prior grants.
fn existing(
    store: &mut LocalStore,
    consent: &Consent,
    id: Key,
    options: (Option<String>, Vec<Key>),
) -> Result<Value> {
    let (expected, offline) = options;
    let p = store.snapshot()?;
    let head = p.head(id.0).ok_or(Error::Missing)?;
    let item: Relationship = wire::read(&p, id, head, PROVIDER)?;
    item.preflight(consent, &offline)?;
    let candidate = item.formula.evaluate(&p, consent)?;
    let Some(token) = expected else {
        return item.observe(&p, head, &candidate);
    };
    if !consent.allowed.contains(&id) {
        return Err(Error::Denied);
    }
    if token != wire::token(head) {
        return Err(Error::Conflict);
    }
    candidate.publish(store, item.formula, (id, Some(head), consent.withdraw))
}

/// Failure results omit values. Preserve operational errors at the executable boundary.
pub(super) fn run(store: &mut LocalStore, consent: &Consent, command: Command) -> Result<Value> {
    let p = store.snapshot()?;
    let outcome = match command {
        Command::Tools { host, selection } => Ok(tools(&p, consent, &host, selection)),
        Command::Create { formula } => formula.evaluate(&p, consent).and_then(|candidate| {
            candidate.publish(store, formula, (Key(fresh()?), None, consent.withdraw))
        }),
        Command::Status { id, offline } => existing(store, consent, id, (None, offline)),
        Command::Refresh {
            id,
            expected,
            offline,
        } => existing(store, consent, id, (Some(expected), offline)),
    };
    match outcome {
        Err(Error::Denied) => Ok(json!({"state":"denied"})),
        Err(Error::Missing | Error::Invalid | Error::Bounds) => Ok(json!({"state":"broken"})),
        other => other,
    }
}
