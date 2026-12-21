pub mod consumer;
pub mod inner;
pub use inner::original as renamed;

pub fn only_unit_tested() -> u8 {
    1
}

pub fn gated_by_macro() -> u8 {
    2
}

macro_rules! call {
    ($e:expr) => {
        $e
    };
}

#[test]
fn unit() {
    let _ = only_unit_tested();
}

#[cfg(test)]
call! { gated_by_macro() }
