//! The token conversion trait requires a validated semantic wrapper.

use cabochon_enfilade::Token;

struct PlainType;

fn misuse() { let _ = PlainType::from_bytes([1; 16]); }

fn main() {}
