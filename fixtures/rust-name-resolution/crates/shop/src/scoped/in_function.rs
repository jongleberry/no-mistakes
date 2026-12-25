// A fragment included in a function body adds no names to the module.
use crate::limits::*;

pub fn run() -> u64 {
    include!("fragment.rs");
    local()
}
