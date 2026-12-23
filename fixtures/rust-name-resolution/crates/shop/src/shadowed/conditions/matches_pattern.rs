use crate::shadowed::*;

pub fn is_high(given: Option<u64>) -> bool {
    matches!(given, Some(ceiling) if ceiling > 3) || ceiling().is_some()
}
