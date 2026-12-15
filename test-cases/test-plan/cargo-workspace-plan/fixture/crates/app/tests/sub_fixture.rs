const SAMPLE: &str = include_str!("../fixtures/sample/input.txt");
const MANIFEST_SAMPLE: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/fixtures/sample/input.txt"
));

#[test]
fn test_fixture() {
    let joined = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("fixtures")
        .join("sample")
        .join("input.txt");
    let dotdot = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("fixtures/sample/input.txt");
    assert!(!SAMPLE.is_empty() && !MANIFEST_SAMPLE.is_empty());
    assert!(joined.ends_with("input.txt") && dotdot.ends_with("input.txt"));
}

#[test]
fn fixture_field_is_not_a_path() {
    let fields = std::collections::HashMap::from([("fixtures", 1)]);
    let _ = fields["fixtures"];
}

#[test]
fn reads_shared_file() {
    let _ = include_str!("../../../fixtures/shared/example.txt");
}

#[test]
fn dynamic_join_is_not_a_directory_read() {
    let name = std::env::var("CASE_NAME").unwrap();
    let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("fixtures")
        .join(name)
        .join("input.txt");
    let _ = std::fs::read_to_string(path);
}

#[test]
fn dynamic_literal_base_is_not_a_directory_read() {
    let name = std::env::var("CASE_NAME").unwrap();
    let _ = std::path::Path::new("fixtures").join(name);
}
