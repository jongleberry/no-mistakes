pub const RULE_ID: &str = "sample-rule";

#[path = "../../crate-b/src/shared.rs"]
mod shared;

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    const DATA: &str = include_str!("../../../fixtures/sample-data/item.txt");

    fn fixture_dir() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../test-cases/rules/sample-rule/fixture")
    }

    #[test]
    fn loads_sample_rule() {
        let _ = (DATA, fixture_dir());
        insta::with_settings!({
            snapshot_path => format!("{}/../crate-b/tests/snapshots", env!("CARGO_MANIFEST_DIR")),
            prepend_module_to_snapshot => false,
        }, {
            insta::assert_snapshot!("moved_snap", "");
        });
    }
}
