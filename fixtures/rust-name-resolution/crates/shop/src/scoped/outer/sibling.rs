use super::tools::*;
use super::vault::*;

pub fn open(_: Shared, _: Parent) -> u64 {
    clamp(1)
}
