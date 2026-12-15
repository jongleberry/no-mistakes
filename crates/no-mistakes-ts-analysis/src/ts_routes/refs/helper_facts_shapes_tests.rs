use super::tests::route_fixture_source;
use super::*;

#[test]
fn summarizes_route_helper_edge_expression_shapes() {
    let source = route_fixture_source("route-helper-edge-shapes.ts");
    let facts = extract_route_ref_facts(&source, "edge-shapes.ts");
    let helper = |name: &str| {
        facts
            .route_helpers
            .iter()
            .find(|helper| helper.name == name)
            .map(|helper| helper.patterns.clone())
            .unwrap_or_default()
    };
    assert_eq!(helper("logicalHref"), vec!["/logical/*"]);
    assert_eq!(helper("assertedHref"), vec!["/asserted/*"]);
    assert_eq!(helper("angleAssertedHref"), vec!["/angle/*"]);
    assert_eq!(helper("wrappedObjectHref"), vec!["/object/*"]);
    assert!(helper("missingReturnHref").is_empty());
    let capped_patterns = helper("cappedHref");
    assert_eq!(capped_patterns.len(), 16);
    assert!(capped_patterns.contains(&"/a/c/e/g/i".to_string()));
    assert!(capped_patterns.contains(&"/a/d/f/h/j".to_string()));
    assert!(!capped_patterns.contains(&"/z/y/x/w/v".to_string()));
    assert_eq!(helper("branchedHref"), vec!["/active/*", "/archive/*"]);
    assert_eq!(
        helper("localBranchHref"),
        vec!["/active-local/*", "/archive-local/*"]
    );
    assert_eq!(helper("deadReturnHref"), vec!["/dead-live/*"]);
    assert_eq!(
        helper("nestedStatementHref"),
        vec![
            "/nested-block/*",
            "/nested-catch/*",
            "/nested-switch-default/*",
            "/nested-switch/*",
            "/nested-try/*"
        ]
    );
    assert_eq!(
        helper("nestedBranchEnvIsolationHref"),
        vec!["/nested-branch-archive/*", "/nested-branch/*"]
    );
    assert_eq!(helper("topLevelBlockReturnHref"), vec!["/block-return/*"]);
    assert_eq!(
        helper("topLevelBlockAssignHref"),
        vec!["/block-assign/*/details"]
    );
    assert_eq!(
        helper("reassignedHref"),
        vec!["/users/*", "/users/*/tabs/*"]
    );
    assert_eq!(
        helper("assignedHref"),
        vec!["/assigned/*", "/assigned/*/tabs/*"]
    );
    assert_eq!(helper("topLevelAssignedHref"), vec!["/top/*/edit"]);
    assert_eq!(
        helper("memberAssignmentIgnoredHref"),
        vec!["/member-assignment/*"]
    );
    assert_eq!(helper("destructuredLocalHref"), vec!["/destructured/*"]);
    assert_eq!(
        helper("reassignedBranchHref"),
        vec!["/items/*/a", "/items/*/b"]
    );
    assert_eq!(
        helper("switchHref"),
        vec!["/orgs/*", "/unknown/*", "/users/*"]
    );
    assert_eq!(
        helper("reassignedSwitchHref"),
        vec!["/switch/*", "/switch/*/settings"]
    );
    assert_eq!(
        helper("switchAllBranchesAssignedHref"),
        vec!["/switch-all/*/default", "/switch-all/*/settings"]
    );
    assert_eq!(
        helper("switchFallthroughHref"),
        vec!["/fallthrough/*", "/fallthrough/*/a/b", "/fallthrough/*/b"]
    );
    assert_eq!(helper("emptySwitchHref"), vec!["/empty-switch/*"]);
    assert_eq!(helper("tryHref"), vec!["/fallback/*", "/try/*"]);
    assert_eq!(helper("tryFinallyHref"), vec!["/finally/*"]);
    assert!(helper("catchParamShadowHref").is_empty());
    assert_eq!(helper("urlObjectHref"), vec!["/object/*"]);
    assert_eq!(helper("spreadObjectHref"), vec!["/spread/*"]);
}

#[test]
fn summarizes_deep_route_helper_calls_as_wildcards() {
    let source = route_fixture_source("route-helper-deep.ts");
    let facts = extract_route_ref_facts(&source, "deep-href.ts");
    let helper = facts
        .route_helpers
        .iter()
        .find(|helper| helper.name == "deepHref")
        .expect("deep helper should be summarized");
    assert_eq!(helper.patterns, vec!["/deep/*"]);
}

#[test]
fn records_helper_calls_only_in_route_contexts() {
    let source = route_fixture_source("route-helper-route-contexts.tsx");
    let facts = extract_route_ref_facts(&source, "component.tsx");
    assert_eq!(facts.route_helper_refs.len(), 38);
    assert!(facts
        .route_helper_refs
        .iter()
        .all(|route_ref| route_ref.callee == "entityHref"));
    assert_eq!(
        facts
            .route_helper_refs
            .iter()
            .filter_map(|route_ref| route_ref.wrapper_pattern.as_deref())
            .collect::<Vec<_>>(),
        vec![
            "/admin{route_helper}",
            "{route_helper}/settings",
            "/admin/{route_helper}/settings",
            "/admin{route_helper}",
        ]
    );
}

#[test]
fn records_same_file_exported_route_helper_calls() {
    let source = route_fixture_source("route-helper-exported-local-ref.tsx");
    let facts = extract_route_ref_facts(&source, "component.tsx");
    assert_eq!(facts.route_helpers.len(), 1);
    assert_eq!(facts.route_helper_refs.len(), 1);
    assert_eq!(facts.route_helper_refs[0].callee, "entityHref");
}

#[test]
fn records_same_file_exported_const_route_helper_calls() {
    let source = route_fixture_source("route-helper-exported-local-const-ref.tsx");
    let facts = extract_route_ref_facts(&source, "component.tsx");
    assert_eq!(facts.route_helpers.len(), 1);
    assert_eq!(facts.route_helper_refs.len(), 1);
    assert_eq!(facts.route_helper_refs[0].callee, "entityHref");
}
