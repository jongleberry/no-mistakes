use super::{check, CheckFactMap, COMPONENT_SPREADS, NEVER_REEXPORTS, RULES};
use no_mistakes_core::codebase::check_facts::{
    collect_check_facts, CheckFactPlan, FamilyPathScope,
};
use no_mistakes_core::codebase::dependencies::graph::from_raw_maps;
use no_mistakes_core::codebase::ts_source::facts::TsFactPlan;
use no_mistakes_core::config::v2::load_v2_config;
use std::path::PathBuf;
use std::sync::Arc;

fn fixture_root() -> PathBuf {
    no_mistakes_core::test_support::rule_fixture_root("cross-module")
        .canonicalize()
        .unwrap()
}

#[test]
fn scoped_symbols_preserve_cross_module_fact_demand() {
    crate::tests::ensure_installed();
    let root = fixture_root();
    let outside = root.join("outside-symbols-scope.tsx");
    let symbols_paths = FamilyPathScope::Only(Arc::new(
        [root.join("type-star-alternate.ts")].into_iter().collect(),
    ));
    for graph in [
        TsFactPlan {
            never_reexports: true,
            ..Default::default()
        },
        TsFactPlan {
            component_spreads: true,
            ..Default::default()
        },
    ] {
        for symbols in [true, false] {
            let facts = collect_check_facts(
                &root,
                vec![outside.clone()],
                CheckFactPlan {
                    symbols,
                    symbols_paths: symbols_paths.clone(),
                    graph,
                    ..Default::default()
                },
            );
            let file = facts.ts.get(&outside).unwrap();
            assert!(file.ts.symbols.is_some(), "{graph:?}");
            assert!(file.ts.cross_module.is_some(), "{graph:?}");
            assert!(facts.graph_plan().symbols, "{graph:?}");
        }
    }
}

#[test]
fn selected_files_with_missing_facts_respect_report_policy() {
    crate::tests::ensure_installed();
    let root = fixture_root();
    let relative = "outside-symbols-scope.tsx";
    let files = vec![root.join(relative)];
    let config = load_v2_config(&root, Some(&root.join("../configs/scoped-symbols.yml"))).unwrap();
    let graph = from_raw_maps(root.clone(), Default::default(), Default::default());
    let mut missing_file = CheckFactMap::default();
    missing_file.files = files.clone();
    let mut missing_symbols = collect_check_facts(
        &root,
        files.clone(),
        CheckFactPlan {
            graph: TsFactPlan {
                never_reexports: true,
                component_spreads: true,
                ..Default::default()
            },
            ..Default::default()
        },
    );
    let selected = Arc::get_mut(missing_symbols.ts.get_mut(&files[0]).unwrap()).unwrap();
    let ts = Arc::make_mut(&mut selected.ts);
    assert!(ts.symbols.take().is_some());
    assert!(ts.cross_module.is_some());

    for rule in RULES {
        let other_projection = collect_check_facts(
            &root,
            files.clone(),
            CheckFactPlan {
                symbols: true,
                graph: TsFactPlan {
                    never_reexports: rule == COMPONENT_SPREADS,
                    component_spreads: rule == NEVER_REEXPORTS,
                    ..Default::default()
                },
                ..Default::default()
            },
        );
        for facts in [&missing_file, &missing_symbols, &other_projection] {
            let report = check(&graph, &config, facts, rule).unwrap();
            assert!(report.advisories.is_empty());
            let [finding] = report.findings.as_slice() else {
                panic!("expected one {rule} finding, got {:?}", report.findings);
            };
            assert_eq!(finding.file, relative);
            assert_eq!(finding.rule, rule);
            assert_eq!(finding.target.as_deref(), Some("unanalyzable"));
            assert!(finding
                .message
                .contains("missing prepared module bindings or source facts"));
        }
    }
}

#[test]
fn never_reexports_cover_cross_module_binding_kinds() {
    crate::tests::ensure_installed();
    let root = fixture_root();
    let findings = no_mistakes_core::codebase::rules::run_check(
        &root,
        Some(&root.join("../configs/definite.yml")),
        None,
    )
    .unwrap();
    assert_eq!(findings.len(), 7, "{findings:#?}");
    for (line, target) in [(3, "Draft"), (4, "Imported"), (5, "Relayed")] {
        assert!(
            findings.iter().any(|finding| {
                finding.file == "type-entry.ts"
                    && finding.line == line
                    && finding.target.as_deref() == Some(target)
                    && finding.message.contains("exposes the `never` placeholder")
            }),
            "missing {target}: {findings:#?}"
        );
    }
}

#[test]
fn never_reexports_follow_nested_star_reexports() {
    crate::tests::ensure_installed();
    let root = fixture_root();
    let findings = no_mistakes_core::codebase::rules::run_check(
        &root,
        Some(&root.join("../configs/diamond.yml")),
        None,
    )
    .unwrap();
    assert_eq!(findings.len(), 2, "{findings:#?}");
    for file in ["type-diamond-entry.ts", "type-diamond-cycle-entry.ts"] {
        assert!(
            findings.iter().any(|finding| {
                finding.file == file
                    && finding.target.as_deref() == Some("Relayed")
                    && finding.message.contains("exposes the `never` placeholder")
            }),
            "missing {file}: {findings:#?}"
        );
    }
}

#[test]
fn never_reexports_cover_nested_star_cycles_and_ambiguity() {
    crate::tests::ensure_installed();
    let root = fixture_root();
    let findings = no_mistakes_core::codebase::rules::run_check(
        &root,
        Some(&root.join("../configs/edges.yml")),
        None,
    )
    .unwrap();
    assert_eq!(findings.len(), 15, "{findings:#?}");
    assert!(findings.iter().any(|finding| {
        finding.file == "component-boundaries.tsx"
            && finding.line == 47
            && finding.target.as_deref() == Some("data-testid")
    }));
    assert!(
        findings.iter().any(|finding| {
            finding.file == "type-edge.ts"
                && finding.line == 1
                && finding.target.as_deref() == Some("Relayed")
                && finding.message.contains("exposes the `never` placeholder")
        }),
        "missing nested star finding: {findings:#?}"
    );
    assert!(
        findings.iter().all(|finding| {
            finding.file != "type-incomplete.ts" && finding.file != "type-star-ambiguous.ts"
        }),
        "ambiguous or incomplete stars must not become never findings: {findings:#?}"
    );
}

#[test]
fn type_reexports_follow_nested_runtime_star_reexports() {
    crate::tests::ensure_installed();
    let root = fixture_root();
    let findings = no_mistakes_core::codebase::rules::run_check(
        &root,
        Some(&root.join("../configs/runtime-star.yml")),
        None,
    )
    .unwrap();
    let [finding] = findings.as_slice() else {
        panic!("expected one runtime star finding, got {findings:#?}");
    };
    assert_eq!(finding.file, "type-runtime-star-entry.ts");
    assert_eq!(finding.target.as_deref(), Some("RuntimeStarred"));
    assert!(finding.message.contains("exposes the `never` placeholder"));
}

#[test]
fn type_reexports_use_their_own_load_kind_target() {
    crate::tests::ensure_installed();
    let root = fixture_root();
    let findings = no_mistakes_core::codebase::rules::run_check(
        &root,
        Some(&root.join("../configs/dual.yml")),
        None,
    )
    .unwrap();
    assert!(findings.is_empty(), "{findings:#?}");
}

#[test]
fn mixed_type_reexports_use_their_declaration_operation_target() {
    crate::tests::ensure_installed();
    let root = fixture_root();
    let findings = no_mistakes_core::codebase::rules::run_check(
        &root,
        Some(&root.join("../configs/mixed.yml")),
        None,
    )
    .unwrap();

    for (line, target) in [(3, "MixedDirect"), (4, "MixedImported")] {
        assert!(
            findings.iter().any(|finding| {
                finding.file == "type-mixed-entry.ts"
                    && finding.line == line
                    && finding.target.as_deref() == Some(target)
                    && finding.message.contains("exposes the `never` placeholder")
            }),
            "missing {target}: {findings:#?}"
        );
    }
}

#[test]
fn mixed_type_imports_and_reexports_use_workspace_type_targets() {
    crate::tests::ensure_installed();
    let root = fixture_root();
    let findings = no_mistakes_core::codebase::rules::run_check(
        &root,
        Some(&root.join("../configs/mixed-package.yml")),
        None,
    )
    .unwrap();

    assert_eq!(findings.len(), 2, "{findings:#?}");
    for (line, target) in [(2, "MixedPackageDraft"), (3, "MixedImportedPackageDraft")] {
        assert!(
            findings.iter().any(|finding| {
                finding.file == "type-mixed-package-entry.ts"
                    && finding.line == line
                    && finding.target.as_deref() == Some(target)
                    && finding.message.contains("exposes the `never` placeholder")
            }),
            "missing {target}: {findings:#?}"
        );
    }
    assert!(
        !findings
            .iter()
            .any(|finding| { finding.target.as_deref() == Some("MixedPackageClean") }),
        "runtime target leaked into type resolution: {findings:#?}"
    );
}

#[test]
fn component_spreads_follow_workspace_runtime_entries_for_value_imports() {
    crate::tests::ensure_installed();
    let root = fixture_root();
    let findings = no_mistakes_core::codebase::rules::run_check(
        &root,
        Some(&root.join("../configs/runtime-package-components.yml")),
        None,
    )
    .unwrap();
    let [finding] = findings.as_slice() else {
        panic!("expected one forwarding-component finding, got {findings:#?}");
    };
    assert_eq!(finding.rule, COMPONENT_SPREADS);
    assert_eq!(finding.file, "component-runtime-package-entry.tsx");
    assert_eq!(finding.line, 7);
    assert_ne!(finding.target.as_deref(), Some("unanalyzable"));
}
