use audit::Entry;
use money::Price;
use shared::prelude::*;
use shared::Money;

pub fn checkout(amount: Money, price: Price, entry: Entry, clock: Clock) {
    let _ = (amount, price, entry, clock);
}
