use super::*;
use crate::codebase::ts_source::VisiblePathSnapshot;

fn fixture() -> tempfile::TempDir {
    crate::test_support::materialize_saved_fixture(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/ci-prepared-secret-inventory"),
    )
}

#[test]
fn absent_ci_demand_leaves_all_yaml_unread() {
    let fixture = fixture();
    let root = fixture.path();
    let snapshot = VisiblePathSnapshot::new(root);
    let sources = snapshot.source_store_for(root);
    assert!(PreparedWorkflowTopologyInputs::for_config(
        root,
        &NoMistakesConfig::default(),
        &snapshot,
        &sources,
    )
    .is_none());
    assert_eq!(sources.physical_read_count(), 0);
    assert_eq!(sources.yaml_parse_count(), 0);
}
