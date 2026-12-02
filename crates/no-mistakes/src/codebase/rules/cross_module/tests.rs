use super::{check, CheckFactMap, COMPONENT_SPREADS, NEVER_REEXPORTS, RULES};
use crate::codebase::check_facts::{collect_check_facts, CheckFactPlan, FamilyPathScope};
use crate::codebase::dependencies::graph::test_support::from_raw_maps;
use crate::codebase::ts_source::facts::TsFactPlan;
use crate::config::v2::load_v2_config;
use std::path::PathBuf;
use std::sync::Arc;

fn fixture_root() -> PathBuf {
    crate::test_support::rule_fixture_root("cross-module")
        .canonicalize()
        .unwrap()
}

#[test]
fn scoped_symbols_preserve_cross_module_fact_demand() {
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
    let root = fixture_root();
    let relative = "outside-symbols-scope.tsx";
    let files = vec![root.join(relative)];
    let config = load_v2_config(&root, Some(&root.join("../configs/scoped-symbols.yml"))).unwrap();
    let graph = from_raw_maps(root.clone(), Default::default(), Default::default());
    let missing_file = CheckFactMap {
        files: files.clone(),
        ..Default::default()
    };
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
