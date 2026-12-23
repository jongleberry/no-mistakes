// A named re-export, a glob re-export and a renamed re-export.
use crate::catalog::{price_of, Item, StockLevel};

pub fn total(level: &StockLevel) -> u64 {
    let _ = Item::new("tea");
    price_of(level.0)
}

#[cfg(test)]
mod tests;
