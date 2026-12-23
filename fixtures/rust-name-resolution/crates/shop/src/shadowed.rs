// Only `inherited` uses `limits`. The other children declare the name themselves.
use crate::limits::*;

mod inner {
    pub fn clamp(value: u64) -> u64 {
        value
    }
}

mod variables;
mod items;
mod explicit;
mod inherited;
