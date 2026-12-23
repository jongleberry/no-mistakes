use crate::labels::*;
use crate::wording::label;

pub fn describe() -> u64 {
    label!(1) + label(2)
}
