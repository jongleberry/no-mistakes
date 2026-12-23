// Imports in a function body reach only that function.
mod tally {
    pub fn tally(value: u64) -> u64 {
        value
    }
}

enum Size {
    Small,
    Large,
}

pub fn inside() -> u64 {
    use crate::catalog::*;
    price_of(1)
}

pub fn outside() -> u64 {
    use tally::tally;
    tally(1)
}

fn width(size: &Size) -> u64 {
    use Size::*;
    match size {
        Small => 1,
        Large => 2,
    }
}
