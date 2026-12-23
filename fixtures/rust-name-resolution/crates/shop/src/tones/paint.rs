use crate::tones::*;

pub fn is_warm(name: &str) -> bool {
    let tone = if name == "red" { Warm } else { Cold };
    matches!(tone, Warm)
}
