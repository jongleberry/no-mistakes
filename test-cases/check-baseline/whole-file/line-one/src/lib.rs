//! Orders.
pub fn total(a: u32) -> u32 {
    let tax = a / 10;
    a + tax
}
