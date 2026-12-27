pub use crate::alpha::spark as exported_spark;
use crate::alpha::spark as local_spark;

pub fn run_dual() -> u32 {
    local_spark()
}
