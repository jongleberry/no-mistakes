pub mod bridge;
pub mod consumer;
pub mod helpers;
pub mod inner_items;

pub mod outer {
    pub mod inner;
}

pub mod real {
    pub struct Thing;

    impl Thing {
        pub fn new() -> Thing {
            Thing
        }
    }
}

pub mod cycle_a {
    pub use crate::cycle_b::*;
    pub use crate::real::*;

    pub fn cycle_a_item() {}
}

pub mod cycle_b {
    pub use crate::cycle_a::*;

    pub fn cycle_b_item() {}
}

#[cfg(test)]
const TEST_VALUE: u8 = helpers::const_only();

pub fn make() -> real::Thing {
    cycle_a::Thing::new()
}
