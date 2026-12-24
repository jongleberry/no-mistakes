mod shapes;
mod unexported;
mod v1;
pub mod v2;
mod v3;

pub use shapes::*;
pub use std::collections::*;
pub use v2::parse;
pub use v2 as current;
pub use v3::{indent, tab as tabulate};

#[cfg(unix)]
pub use v1::separator;
#[cfg(windows)]
pub use v2::separator;

pub fn version() -> i32 {
    2
}
