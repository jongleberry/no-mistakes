// Sorts before `amount.rs` and `lib.rs`, and only the `impl` of an imported type
// leads here. A baseline row must keep its target.
use crate::Amount;

impl Amount {
    pub fn doubled(&self) -> u64 {
        self.0 * 2
    }
}
