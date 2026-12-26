pub mod reed;
use crate::reed::{grow, trim as prune};

pub fn bloom() {
    grow();
    prune();
}
