use crate::shadowed::*;

pub fn limit(mut total: u64) -> u64 {
    while let Some(ceiling) = ceiling() {
        if total <= ceiling {
            break;
        }
        total -= ceiling;
    }
    total
}
