use crate::amount::Amount;

pub fn relay(amount: Amount) -> u32 {
    amount.total()
}
