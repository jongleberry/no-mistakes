use std::path::Path;

pub fn resolve_working_dir() -> std::path::PathBuf {
    // Non-test production code reading current_dir must not trigger the rule.
    std::env::current_dir().unwrap()
}

pub fn load_fixture_dir() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/sample")
}
