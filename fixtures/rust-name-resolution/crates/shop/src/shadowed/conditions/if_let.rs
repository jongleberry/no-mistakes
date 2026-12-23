use crate::shadowed::*;

pub fn limit() -> u64 {
    if let Some(ceiling) = ceiling() {
        return ceiling;
    }
    0
}
