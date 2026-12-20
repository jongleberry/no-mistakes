#[cfg(test)]
mod tests {
    use std::path::Path;

    struct PreparedGenericChecks;
    impl PreparedGenericChecks {
        fn new(_: &Path, _: &[&str]) {}
    }

    #[test]
    fn unit_test_passing_manifest_parent() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .to_path_buf();
        PreparedGenericChecks::new(&root, &[]);
    }
}
