pub fn age(start: u64) -> u64 {
    7 - start
}

#[cfg(test)]
mod tests {
    #[test]
    fn has_an_age() {
        assert_eq!(super::age(1), 6);
    }
}
