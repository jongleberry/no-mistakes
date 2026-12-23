use crate::shadowed::*;

pub fn by_nested_function() -> u64 {
    fn clamp(value: u64) -> u64 {
        value
    }
    clamp(1)
}

pub fn by_block_import() -> u64 {
    use std::convert::identity as clamp;
    clamp(1)
}

pub fn by_type_parameter<Cap>(cap: Cap) -> Cap {
    cap
}

pub fn by_const_parameter<const STEP: u64>() -> u64 {
    STEP
}
