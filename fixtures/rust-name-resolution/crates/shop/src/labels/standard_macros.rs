use crate::labels::*;

pub fn describe(value: u64) -> Option<String> {
    matches!(value, 1).then(|| format!("{value}"))
}
