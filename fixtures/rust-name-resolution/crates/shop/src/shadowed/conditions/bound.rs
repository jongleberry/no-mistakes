use crate::shadowed::*;

pub fn in_chain(given: Option<fn() -> Option<u64>>) -> u64 {
    if let Some(ceiling) = given
        && let Some(limit) = ceiling()
    {
        return limit;
    }
    0
}

pub fn in_loop(mut given: Vec<fn() -> Option<u64>>) {
    while let Some(ceiling) = given.pop()
        && ceiling().is_some()
    {
        ceiling();
    }
}

pub fn in_guard(given: Option<fn() -> Option<u64>>) -> bool {
    matches!(given, Some(ceiling) if ceiling().is_some())
}

pub fn in_else(given: fn() -> Option<u64>) -> u64 {
    let ceiling = given;
    if let Some(limit) = ceiling() {
        limit
    } else {
        ceiling().unwrap_or(0)
    }
}
