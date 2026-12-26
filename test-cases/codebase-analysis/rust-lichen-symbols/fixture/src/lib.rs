#[path = "actual.rs"]
pub mod grove;
#[path = "grove.rs"]
pub mod other;
pub mod reed;
pub fn sprout() {}
use crate::reed::{grow, trim as prune};

pub fn bloom() {
    grow();
    prune();
    crate::grove::branch();
}
