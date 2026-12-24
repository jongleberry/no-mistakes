pub fn one() -> u64 {
    1
}

// An attribute macro makes its tests.
#[cfg(test)]
mod cases;
