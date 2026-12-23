// A constant in a pattern looks the same as a new variable.
use crate::limits::*;

pub fn is_step(value: u64) -> bool {
    matches!(value, STEP)
}

pub fn describe(value: u64) -> &'static str {
    match value {
        STEP => "step",
        _ => "other",
    }
}
