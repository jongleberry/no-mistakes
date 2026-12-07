use std::path::PathBuf;

fn rule_fixture_root(rule: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules")
        .join(rule)
        .join("fixture")
}

pub fn load_deleted_fixture() -> PathBuf {
    rule_fixture_root("sample-rule/coverage")
}

pub fn load_deleted_literal_fixture() -> &'static str {
    "../../fixtures/samples/alpha/input.txt"
}
