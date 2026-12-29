use std::collections::{HashMap, HashSet as Set};

pub mod counts {
    pub const START: u8 = 1;
}

mod internal {
    pub const STEP: u8 = 2;
}

/// Start each distinct key at the same count.
pub fn initial(keys: Set<String>) -> HashMap<String, u32> {
    let value = <u32>::from(counts::START + internal::STEP);
    keys.into_iter().map(|key| (key, value)).collect()
}
