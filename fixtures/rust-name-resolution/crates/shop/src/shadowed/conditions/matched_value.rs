use crate::shadowed::*;

pub fn is_high() -> bool {
    matches!(ceiling(), Some(ceiling) if ceiling > 3)
}
