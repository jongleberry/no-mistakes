pub use crate::limits::STEP;

pub fn at_step(v: u32) -> bool {
    match v {
        STEP => true,
        _ => false,
    }
}
