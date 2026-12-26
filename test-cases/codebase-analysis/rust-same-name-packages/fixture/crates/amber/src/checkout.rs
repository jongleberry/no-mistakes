use birch::amount::Amount;
use cedar_ledger::Entry;
use drift::Note;
use grove::Price;

pub fn checkout(amount: Amount, entry: Entry, note: Note, price: Price) -> u32 {
    let _ = (entry, note, price);
    amount.total()
}
