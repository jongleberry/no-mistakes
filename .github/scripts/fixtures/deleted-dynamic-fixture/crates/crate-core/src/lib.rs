pub const RULE_ID: &str = "sample-rule";

pub fn fixture_root() -> &'static str {
    "../../test-cases/rules"
}

pub fn write_cross_crate_snapshot() {
    insta::with_settings!({
        prepend_module_to_snapshot => false,
        snapshot_path => "../../../crates/crate-other/tests/snapshots",
    }, {
        insta::assert_snapshot!("shared_snap", "ok");
    });
}
