//! Authenticate a stale scalar result against its actual revision records.
use cabochon_enfilade::Revision;
use cabochon_store::Project;
use serde_json::{Value, json};

use super::{Address, Formula, Relationship, Rights};
use crate::{Error, Result, wire};

impl Relationship {
    /// Currency grants describe the current balance only. Keep an unverifiable
    /// cache private, including one imported from an untrusted archive.
    pub(super) fn stale(&self, p: &Project, head: Revision, rights: &Rights) -> Result<Value> {
        let sources = &self.formula.sources;
        if sources.len() != self.revisions.len() {
            return Err(Error::Invalid);
        }
        let revision = wire::token(head);
        if sources
            .iter()
            .any(|s| matches!(s.address, Address::Balance))
        {
            return Ok(json!({"state":"stale","revision":revision}));
        }
        let mut values = vec![];
        for (index, (source, token)) in sources.iter().zip(&self.revisions).enumerate() {
            values.push(rights.read(p, index, (source, wire::parse(token)?))?);
        }
        let expression = Formula::parse(&self.formula.expression, sources.len())?;
        if expression.apply(&values)? != self.result {
            return Err(Error::Invalid);
        }
        rights.check()?;
        Ok(
            json!({"state":"stale","revision":revision,"last_success":{"value":self.result,"unit":self.formula.unit()?}}),
        )
    }
}
