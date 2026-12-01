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

#[allow(dead_code)]
fn block_local_module() {
    mod example_contracts {}
}
