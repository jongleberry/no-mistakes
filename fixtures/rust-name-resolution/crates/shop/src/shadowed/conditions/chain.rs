use crate::shadowed::*;

pub fn limit(given: Option<u64>) -> u64 {
    if let Some(step) = given
        && let Some(ceiling) = ceiling()
        && step < ceiling
    {
        return ceiling;
    }
    0
}
