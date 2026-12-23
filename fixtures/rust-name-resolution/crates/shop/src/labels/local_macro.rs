use crate::labels::*;

macro_rules! tag {
    ($value:expr) => {
        $value
    };
}

pub fn describe() -> u64 {
    tag!(1)
}
