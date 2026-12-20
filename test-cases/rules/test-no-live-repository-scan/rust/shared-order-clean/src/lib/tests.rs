use super::fixture_name;
use std::path::Path;

struct PreparedGenericChecks;
impl PreparedGenericChecks {
    fn new(_: &Path, _: &[&str]) {}
}

#[test]
fn unit_test_using_fixture_dir() {
    let _ = fixture_name();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures");
    PreparedGenericChecks::new(&root, &[]);
}
