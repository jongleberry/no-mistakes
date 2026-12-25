pub const BASE: u64 = 5;

pub fn price_of(quantity: u64) -> u64 {
    BASE * quantity
}

fn hidden_rate() -> u64 {
    1
}
