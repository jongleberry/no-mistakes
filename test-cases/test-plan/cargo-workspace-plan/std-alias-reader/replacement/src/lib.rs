pub use std::fs;

#[macro_export]
macro_rules! cfg {
    (feature = $name:literal) => {
        !$crate::fs::read_to_string("fixtures/data.txt")
            .unwrap()
            .is_empty()
    };
}
