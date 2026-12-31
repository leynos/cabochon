//! Valid identities and revisions each satisfy their distinct API boundary.

use cabochon_enfilade::{ObjectId, Revision, Token, ZeroToken};

fn takes_object(_: ObjectId) {}
fn takes_revision(_: Revision) {}

fn main() -> Result<(), ZeroToken> {
    takes_object(ObjectId::from_bytes([1; 16])?);
    takes_revision(Revision::from_bytes([2; 16])?);
    Ok(())
}
