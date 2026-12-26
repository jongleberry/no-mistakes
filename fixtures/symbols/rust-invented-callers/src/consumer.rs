use crate::badge::Badge;
use crate::codec::{quote, B};
use crate::faults::Error;

pub fn consume(bytes: &[u8]) -> (Error, usize, usize, &'static str) {
    let badge = Badge::new();
    (Error, B(bytes), quote(bytes), badge.label())
}
