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
    let before =
        super::super::importer_locator_index(&crate::lockfile::pnpm::parse_importers_for_impact(
            &fixture_text("fixtures/test-plan/pnpm-impact/peer-bump/fixture/pnpm-lock.yaml"),
        ));
    let names = changed_peers(
        "1.0.0(bridge@2.0.0(@demo/types@1.0.0))",
        "1.0.0(bridge@2.0.0(@demo/types@1.0.1))",
        &super::super::importer_changes::Declared::new(&before, &before),
    );
    assert_eq!(names, Some((["@demo/types".to_string()].into(), true)));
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

#[test]
fn parent_changes_do_not_seed_an_unchanged_child_in_another_workspace() {
    for case in ["upgrade", "first"] {
        let load = |side| {
            fixture_text(format!(
                "fixtures/test-plan/pnpm-impact/peer-{case}-{side}.yaml"
            ))
        };
        let old = load("old");
        let new = load("new");
        for (before, after) in [(&old, &new), (&new, &old)] {
            let impact = plan_impact(before, after, []);
            let expected = if case == "upgrade" {
                vec!["adapter", "engine"]
            } else {
                vec!["engine"]
            };
            assert_eq!(impact.names, expected, "{case}");
            assert!(impact.optional_names.is_empty(), "{case}: {impact:?}");
        }
    }
}

#[test]
fn nested_suffixes_preserve_ordinary_edges_and_ambiguous_changes() {
    for case in ["ordinary", "rearranged"] {
        let load = |side| {
            fixture_text(format!(
                "fixtures/test-plan/pnpm-impact/peer-{case}-{side}.yaml"
            ))
        };
        let impact = plan_impact(&load("old"), &load("new"), []);
        assert_eq!(impact.importer_paths["adapter"], ["app"], "{case}");
        assert_eq!(impact.importer_paths["types"], ["worker"], "{case}");
    }
}

#[test]
fn ordinary_parent_covers_unimported_peers_and_ignores_removed_bindings() {
    for (base, head, expected) in [
        (
            "covered-workspace/pnpm-lock.yaml",
            "covered-workspace/changes/pnpm-lock.yaml",
            vec!["types"],
        ),
        ("peer-removed-old.yaml", "peer-removed-new.yaml", vec![]),
    ] {
        let load = |file| fixture_text(format!("fixtures/test-plan/pnpm-impact/{file}"));
        let old = load(base);
        let new = load(head);
        for (before, after) in [(&old, &new), (&new, &old)] {
            let impact = plan_impact(before, after, []);
            assert_eq!(impact.names, ["adapter"], "{base}");
            assert_eq!(impact.optional_names, expected, "{base}");
        }
    }
}

#[test]
fn auto_installed_peers_are_optional_and_patches_still_matter() {
    for (case, expected, optional) in [
        ("auto", vec!["adapter"], vec!["types"]),
        ("sibling", vec!["adapter"], vec!["types"]),
        ("patched", vec!["types"], vec![]),
    ] {
        let load = |side| {
            fixture_text(format!(
                "fixtures/test-plan/pnpm-impact/peer-{case}/fixture/{side}pnpm-lock.yaml"
            ))
        };
        let old = load("");
        let new = load("changes/");
        for (before, after) in [(&old, &new), (&new, &old)] {
            let impact = plan_impact(before, after, ["types".into()]);
            assert_eq!(impact.names, expected, "{case}");
            assert_eq!(impact.optional_names, optional, "{case}");
        }
    }
    let old = fixture_text("fixtures/test-plan/pnpm-impact/peer-patched/fixture/pnpm-lock.yaml");
    let new = fixture_text("fixtures/test-plan/pnpm-impact/peer-patch-changed.yaml");
    assert_eq!(plan_impact(&old, &new, []).names, ["adapter"]);
}

#[test]
fn stale_suffix_keeps_the_carrier_without_seeding_the_pinned_peer() {
    let old = fixture_text("fixtures/test-plan/pnpm-impact/peer-stale/fixture/pnpm-lock.yaml");
    let new =
        fixture_text("fixtures/test-plan/pnpm-impact/peer-stale/fixture/changes/pnpm-lock.yaml");
    for (before, after) in [(&old, &new), (&new, &old)] {
        let impact = plan_impact(before, after, []);
        assert_eq!(impact.names, ["adapter"]);
        assert_eq!(impact.importer_paths["adapter"], ["app"]);
        assert!(impact.optional_names.is_empty());
    }
}

#[test]
fn ordinary_pin_does_not_mask_a_nested_change_to_a_peer_with_the_same_name() {
    let old = fixture_text("fixtures/test-plan/pnpm-impact/peer-stale-nested-old.yaml");
    let new = fixture_text("fixtures/test-plan/pnpm-impact/peer-stale-nested-new.yaml");
    let impact = plan_impact(&old, &new, []);
    assert!(
        impact.names.iter().any(|name| name == "types"),
        "{impact:?}"
    );
}

#[test]
fn a_fixed_pin_switch_between_retained_snapshots_only_seeds_the_changed_alias() {
    let old = fixture_text("fixtures/test-plan/pnpm-impact/peer-fixed-retained-old.yaml");
    let new = fixture_text("fixtures/test-plan/pnpm-impact/peer-fixed-retained-new.yaml");
    let impact = plan_impact(&old, &new, []);
    assert_eq!(impact.names, ["current"]);
    assert_eq!(impact.importer_paths["current"], ["app"]);
}

#[test]
fn parent_switching_between_retained_fixed_pins_does_not_seed_the_peer() {
    let load = |path| {
        fixture_text(format!(
            "fixtures/test-plan/pnpm-impact/peer-stale-parent/fixture/{path}pnpm-lock.yaml"
        ))
    };
    let old = load("");
    let new = load("changes/");
    for (before, after) in [(&old, &new), (&new, &old)] {
        let impact = plan_impact(before, after, []);
        assert_eq!(impact.names, ["adapter"]);
        assert_eq!(impact.importer_paths["adapter"], ["app"]);
        assert!(impact.optional_names.is_empty());
    }
}
