const VALUE: u8 = 1;

#[cfg(test)]
mod checks {
    #[test]
    fn references_the_root_module() {
        assert_eq!(::subject::VALUE, 1);
    }
}
