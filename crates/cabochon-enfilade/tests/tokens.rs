//! Verify token bytes and reserved zero values through public constructors.

use cabochon_enfilade::{ObjectId, Revision, Token};
use rstest::rstest;

#[rstest]
fn identity_and_revision_preserve_bytes_and_reject_zero() {
    let bytes = std::array::from_fn(|i| u8::try_from(i).expect("16 bytes"));
    assert_eq!(
        ObjectId::from_bytes(bytes).map(|id| id.to_bytes()),
        Ok(bytes),
        "object byte order"
    );
    assert_eq!(
        Revision::from_bytes(bytes).map(|id| id.to_bytes()),
        Ok(bytes),
        "revision byte order"
    );
    assert!(
        Revision::from_bytes([0; 16]).is_err(),
        "zero revision accepted"
    );
    assert!(
        ObjectId::from_bytes([0; 16]).is_err(),
        "zero identity accepted"
    );
}
