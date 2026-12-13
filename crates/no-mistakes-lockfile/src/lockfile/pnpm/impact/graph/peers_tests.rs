use super::peers::changed_peers;
use crate::lockfile::pnpm::plan_impact;
use crate::test_support::fixture_text;

#[test]
fn peer_suffix_change_keeps_only_the_peer_workspace() {
    let old = fixture_text("fixtures/test-plan/pnpm-impact/peer-bump/fixture/pnpm-lock.yaml");
    let new =
        fixture_text("fixtures/test-plan/pnpm-impact/peer-bump/fixture/changes/pnpm-lock.yaml");
    let impact = plan_impact(&old, &new, ["@demo/types".into()]);
    assert_eq!(impact.names, ["@demo/types"]);
    assert_eq!(impact.importer_paths["@demo/types"], ["worker"]);
    assert!(impact.optional_names.is_empty());
}

#[test]
fn snapshot_rebinding_between_existing_versions_still_targets_the_peer() {
    let old = fixture_text("fixtures/test-plan/pnpm-impact/peer-rebind-old.yaml");
    let new = fixture_text("fixtures/test-plan/pnpm-impact/peer-rebind-new.yaml");
    let impact = plan_impact(&old, &new, []);
    assert_eq!(impact.names, ["types"]);
    assert_eq!(impact.importer_paths["types"], ["worker"]);
}

#[test]
fn nested_peer_change_does_not_seed_the_enclosing_peer() {
    let names = changed_peers(
        "1.0.0(bridge@2.0.0(@demo/types@1.0.0))",
        "1.0.0(bridge@2.0.0(@demo/types@1.0.1))",
    );
    assert_eq!(names, Some(["@demo/types".to_string()].into()));
}

#[test]
fn peer_references_keep_exact_workspace_and_nested_context() {
    for (case, peer, importer) in [
        ("retained", "types", "worker"),
        ("nested", "bridge", "app"),
        ("shared", "types", "app"),
        ("distinct", "engine", "app"),
    ] {
        let load = |side| {
            fixture_text(format!(
                "fixtures/test-plan/pnpm-impact/peer-{case}-{side}.yaml"
            ))
        };
        let impact = plan_impact(&load("old"), &load("new"), []);
        assert_eq!(impact.names, [peer], "{case}");
        assert_eq!(impact.importer_paths[peer], [importer], "{case}");
        assert!(impact.optional_names.is_empty(), "{case}");
    }
}
