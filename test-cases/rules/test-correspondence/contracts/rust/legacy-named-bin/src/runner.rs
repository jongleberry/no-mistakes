const VALUE: u8 = 1;

fn main() {}

#[cfg(test)]
mod checks {
    #[test]
    fn uses_named_binary() {
        assert_eq!(crate::VALUE, 1);
    }
}
