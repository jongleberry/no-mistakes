// Two re-exports lead into another workspace crate.
use crate::currency::Amount;

pub fn print(amount: &Amount) -> String {
    let rounded = crate::currency::round_up(amount.0);
    money::format::plain(rounded)
}
