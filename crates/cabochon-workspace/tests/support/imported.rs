//! Untrusted imported bodies may pass the coordinator but violate note contracts.
use cabochon_enfilade::{ObjectId, Token};
use cabochon_store::{Batch, Edit, LocalStore, fresh};

use super::{Failure, Project, Value};

/// Independently publish a foreign payload under its original contract.
pub fn replace(p: &Project, id: &str, body: &Value) -> Result<String, Failure> {
    let mut bytes = [0; 16];
    hex::decode_to_slice(id, &mut bytes)?;
    let key = ObjectId::from_bytes(bytes)?;
    let mut store = LocalStore::open(p.0.path().to_str().ok_or("directory")?)?;
    let snapshot = store.snapshot()?;
    let head = snapshot.head(key).ok_or("head")?;
    let meta = snapshot.metadata(head).ok_or("contract")?.clone();
    let next = fresh()?;
    let edit = Edit::replace(key, head, next, (meta, serde_json::to_vec(body)?.into()));
    store.commit(&Batch::new(vec![edit]), || true)?;
    Ok(hex::encode(next.to_bytes()))
}
