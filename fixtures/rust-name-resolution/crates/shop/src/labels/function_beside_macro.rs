use crate::labels::*;

macro_rules! badge {
    ($value:expr) => {
        $value
    };
}

pub fn describe() -> u64 {
    badge!(1) + badge(2)
}
