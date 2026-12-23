use crate::shadowed::*;

pub fn limit(given: Option<u64>) -> u64 {
    if let Some(ceiling) = given {
        ceiling
    } else {
        ceiling().unwrap_or(0)
    }
}
