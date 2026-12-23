use crate::labels::*;

pub fn describe() -> u64 {
    macro_rules! label {
        ($value:expr) => {
            $value
        };
    }
    label!(1) + label(2)
}
