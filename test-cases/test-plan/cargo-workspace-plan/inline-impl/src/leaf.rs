pub fn base() -> usize {
    2
}

#[cfg(test)]
mod tests {
    #[test]
    fn is_two() {
        assert_eq!(super::base(), 2);
    }
}
