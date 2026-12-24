use super::STEP;

pub fn now() -> u64 {
    7 * STEP
}

#[cfg(test)]
mod tests {
    #[test]
    fn stands_still() {
        assert_eq!(super::now(), super::now());
    }
}
