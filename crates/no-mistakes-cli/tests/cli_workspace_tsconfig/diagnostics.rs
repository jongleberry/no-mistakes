#[test]
fn automatic_workspace_diagnostics_are_stable_and_identify_ambiguous_ownership() {
    let root = fixture_root();
    let first = dependencies(&root, "apps/ambiguous/src/entry.ts", None);
    let second = dependencies(&root, "apps/ambiguous/src/entry.ts", None);

    assert_eq!(first["diagnostics"], second["diagnostics"]);
    let diagnostics = first["diagnostics"].as_array().unwrap();
    let ambiguous = diagnostics
        .iter()
        .find(|diagnostic| diagnostic.to_string().contains("ambiguous"))
        .unwrap_or_else(|| panic!("expected an ambiguous ownership diagnostic: {diagnostics:#?}"));
    let rendered = ambiguous.to_string();
    assert!(rendered.contains("tsconfig.a.json"), "{ambiguous:#?}");
    assert!(rendered.contains("tsconfig.b.json"), "{ambiguous:#?}");
}

#[test]
fn invalid_automatic_root_config_warns_instead_of_aborting() {
    let root = fixture_root().join("invalid-extends");
    let report = dependencies(&root, "src/entry.ts", None);
    assert!(report["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .any(|diagnostic| diagnostic["kind"] == "invalid-extends"));
}

#[test]
fn unresolved_package_extends_warns_but_keeps_local_aliases() {
    let root = unresolved_package_extends_fixture_root();
    let report = dependencies(&root, "src/entry.ts", None);

    assert!(paths(&report).contains(&"src/value.ts"), "{report:#?}");
    assert!(report["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .any(|diagnostic| {
            diagnostic["kind"] == "invalid-extends"
                && diagnostic["detail"]
                    .as_str()
                    .is_some_and(|detail| detail.contains("@missing/tsconfig"))
        }));
}
