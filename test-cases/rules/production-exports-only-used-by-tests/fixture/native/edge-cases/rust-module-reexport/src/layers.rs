use crate::tools::{self as facade, plant};

pub fn run() {
    #[cfg(feature = "local")]
    use crate::alternatives as facade;
    use facade::plant;
    plant::feed();
}

pub fn shade() {
    use crate::test_garden::*;
    plant::shade();
}
