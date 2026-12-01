pub const VALUE: u8 = 2;

#[cfg(test)]
mod tests {
    const VALUE: u8 = 1;

    #[test]
    fn references_only_the_test_module() {
        mod helper {
            pub fn value() -> u8 {
                super::VALUE
            }
        }
        assert_eq!(helper::value(), 1);
    }
}
