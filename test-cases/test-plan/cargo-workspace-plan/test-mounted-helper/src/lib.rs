// The helpers are mounted for unit tests only, so no build without tests
// compiles them.
pub fn one() -> u8 {
    1
}

#[cfg(test)]
#[path = "../tests/common/mod.rs"]
mod common;

#[cfg(test)]
include!("../tests/support/limits.rs");
