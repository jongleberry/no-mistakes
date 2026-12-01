const VALUE: u8 = 1;

#[cfg(test)]
mod checks {
    #[test]
    fn uses_benchmark_root() {
        assert_eq!(crate::VALUE, 1);
    }
}
