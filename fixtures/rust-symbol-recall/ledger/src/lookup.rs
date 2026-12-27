pub use crate::limits::STEP;

pub fn is_step(value: u64) -> bool {
    match value {
        STEP => true,
        _ => false,
    }
}
