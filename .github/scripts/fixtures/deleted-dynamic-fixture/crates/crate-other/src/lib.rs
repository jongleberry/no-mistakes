pub const RULE_ID: &str = "other-rule";

pub fn samples_dir() -> &'static str {
    "../../fixtures/samples/alpha"
}

pub const SHARED_SNAP: &str = include_str!("../tests/snapshots/shared_snap.snap");
