#[path = "actual.rs"]
pub mod grove;
#[path = "grove.rs"]
pub mod other;
pub mod reed;
pub mod meadow;
pub mod picker;
pub mod left {
    pub use crate::meadow::pluck;
}
pub mod right {
    pub use crate::meadow::pluck;
}
pub mod barrel {
    pub use crate::left::*;
    pub use crate::right::*;
}
pub fn sprout() {}
use crate::reed::{grow, trim as prune};

pub fn bloom() {
    grow();
    prune();
    crate::grove::branch();
}
