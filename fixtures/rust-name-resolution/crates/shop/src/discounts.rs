use crate::platform::open_drawer;
use Kind::*;

pub enum Kind {
    Fixed,
    Percent,
}

pub fn apply(kind: Kind) -> u64 {
    open_drawer();
    match kind {
        Fixed => 1,
        Percent => 2,
    }
}
