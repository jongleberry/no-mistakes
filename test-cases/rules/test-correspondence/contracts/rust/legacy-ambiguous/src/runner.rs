const VALUE: u8 = 1;

fn main() {}

#[cfg(test)]
mod checks {
    #[test]
    fn uses_legacy_binary_root() {
        assert_eq!(crate::VALUE, 1);
    }
}
