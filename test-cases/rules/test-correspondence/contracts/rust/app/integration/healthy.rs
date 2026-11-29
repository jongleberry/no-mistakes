#[cfg(test)]
mod checks {
    #[test]
    fn starts_up() {
        assert!(example_contracts::ENABLED);
    }
}

#[allow(dead_code, non_camel_case_types)]
fn helper() {
    type example_contracts = ();
}
