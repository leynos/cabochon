//! A revision cannot stand in for the identity of a document.

use cabochon_enfilade::{ObjectId, Revision};

fn takes_object(_: ObjectId) {}

fn misuse(revision: Revision) { takes_object(revision); }

fn main() {}
