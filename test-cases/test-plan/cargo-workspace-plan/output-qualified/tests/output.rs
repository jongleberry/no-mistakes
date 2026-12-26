use custom as core;

mod custom {
    pub use std::println as panic;
}

#[test]
fn shadow() {
    core::panic!("hello");
}
