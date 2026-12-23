// `inherited` and `conditions` use `limits`. The other children declare the name
// themselves.
use crate::limits::*;

mod inner {
    pub fn clamp(value: u64) -> u64 {
        value
    }
}

mod conditions;
mod variables;
mod items;
mod explicit;
mod inherited;
