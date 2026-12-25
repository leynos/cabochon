//! Compare generated scenes with an independent recursive interpretation.
//!
//! Each suite uses a fixed seed and counts the cases that reach the behaviour
//! it is meant to test. A generator that drifts away from an interesting class
//! therefore fails, rather than passing without evidence.

#[path = "generated/accessible.rs"]
mod accessible;
#[path = "generated/clips.rs"]
mod clips;
#[path = "generated/damage.rs"]
mod damage;
#[path = "generated/exchange.rs"]
mod exchange;
#[path = "generated/hits.rs"]
mod hits;
#[path = "generated/oracle.rs"]
mod oracle;
#[path = "generated/plane.rs"]
mod plane;
#[path = "generated/resolve.rs"]
mod resolve;
#[path = "support/scanline.rs"]
mod scanline;
#[path = "generated/scene.rs"]
mod scene;
#[path = "generated/tally.rs"]
mod tally;
