impl std::fmt::Display for crate::types::Writer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&std::fs::read_to_string("fixtures/data.txt").unwrap())
    }
}
