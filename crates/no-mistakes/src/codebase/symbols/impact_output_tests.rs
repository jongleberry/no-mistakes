use super::*;
use crate::config::v2::NoMistakesConfig;

#[test]
fn caller_parts_ignores_non_file_backed_nodes() {
    let root = Path::new("/repo");

    assert!(caller_parts(&NodeId::module("react"), root).is_none());
    assert!(caller_parts(
        &NodeId::queue_job(PathBuf::from("/repo/queue.mts"), "send-email"),
        root,
    )
    .is_none());
}

#[test]
fn export_location_errors_include_file_context() {
    let root = Path::new("/repo");
    let mut facts = TsFactMap::new();
    let missing = root.join("missing.mts");
    let missing_err = export_location(&facts, &missing, root, "parseDate", false).unwrap_err();
    assert!(format!("{missing_err:#}").contains("reading /repo/missing.mts"));

    let invalid = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/symbols-output/fixture/src/invalid.mts");
    facts.extend(crate::codebase::ts_source::facts::collect_ts_facts(
        std::slice::from_ref(&invalid),
        crate::codebase::ts_source::facts::TsFactPlan::imports_and_symbols(),
    ));
    let parse_err = export_location(&facts, &invalid, root, "parseDate", false).unwrap_err();
    assert!(format!("{parse_err:#}").contains(": syntax error: "));
}

#[test]
fn export_name_normalizes_default_exports() {
    assert_eq!(export_name(&ExportKind::Default, "NamedDefault"), "default");
    assert_eq!(export_name(&ExportKind::Function, "parseDate"), "parseDate");
}

#[test]
fn suggested_tests_merges_duplicate_test_files() {
    let root = Path::new("/repo");
    let filter = TestFileFilter::new(root, &NoMistakesConfig::default());
    let test_file = PathBuf::from("/repo/src/date.test.mts");
    let entries = vec![
        NodeEntry {
            node: NodeId::file(test_file.clone()),
            depth: 3,
            via: vec![EdgeKind::Import],
            roles: crate::codebase::dependencies::graph::ImportRoles::EMPTY,
            uncertain: false,
        },
        NodeEntry {
            node: NodeId::symbol(test_file, "coversDate"),
            depth: 1,
            via: vec![EdgeKind::TestOf],
            roles: crate::codebase::dependencies::graph::ImportRoles::EMPTY,
            uncertain: false,
        },
        NodeEntry {
            node: NodeId::module("vitest"),
            depth: 1,
            via: vec![EdgeKind::Import],
            roles: crate::codebase::dependencies::graph::ImportRoles::EMPTY,
            uncertain: false,
        },
    ];

    let extra = vec![CallerEntry {
        possible: false,
        file: "src/date.test.mts".to_string(),
        symbol: None,
        depth: 2,
        via: vec!["symbol"],
    }];

    let tests = suggested_tests(
        &entries,
        root,
        &filter,
        &extra,
        &BTreeMap::new(),
        &TsFactMap::new(),
    );

    assert_eq!(tests.len(), 1);
    assert_eq!(tests[0].file, "src/date.test.mts");
    assert_eq!(tests[0].depth, 1);
    assert_eq!(tests[0].via, vec!["import", "symbol", "test"]);
}

#[test]
fn suggested_tests_filters_file_level_edges_without_matching_target_usage() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/tests-impact-symbol/fixture");
    let root = crate::codebase::ts_resolver::normalize_path(&root);
    let filter = TestFileFilter::new(&root, &NoMistakesConfig::default());
    let entries = vec![
        NodeEntry {
            node: NodeId::file(root.join("dynamic-import-caller.test.mts")),
            depth: 1,
            via: vec![EdgeKind::DynamicImport],
            roles: crate::codebase::dependencies::graph::ImportRoles::EMPTY,
            uncertain: false,
        },
        NodeEntry {
            node: NodeId::file(root.join("dynamic-import-unused.test.mts")),
            depth: 1,
            via: vec![EdgeKind::DynamicImport],
            roles: crate::codebase::dependencies::graph::ImportRoles::EMPTY,
            uncertain: false,
        },
    ];
    let mut file_target_symbols = BTreeMap::new();
    file_target_symbols.insert(
        "dynamic-import-unused.test.mts".to_string(),
        BTreeSet::from(["parseDate".to_string()]),
    );

    let facts = impact_test_support::signature_test_facts(&root);
    let tests = suggested_tests(&entries, &root, &filter, &[], &file_target_symbols, &facts);

    assert!(tests.is_empty());
}

#[test]
fn markdown_report_uses_symbol_title_when_roots_are_empty() {
    let report = SignatureImpactReport {
        selection: Default::default(),
        roots: vec![],
        symbol: "parseDate".to_string(),
        definition: SymbolLocation {
            file: "src/date.mts".to_string(),
            symbol: "parseDate".to_string(),
            line: 1,
            kind: "const",
        },
        exports: vec![],
        production_callers: vec![],
        affected_imports: Default::default(),
        test_callers: vec![],
        suggested_tests: vec![],
        warnings: vec![],
        unanalyzed: vec![],
    };
    let mut out = Vec::new();

    write_report(&report, Format::Md, &mut out).unwrap();

    let rendered = String::from_utf8(out).unwrap();
    assert!(rendered.starts_with("# `parseDate`"));
}

#[test]
fn text_reports_render_callers_and_suggested_tests() {
    let report = SignatureImpactReport {
        selection: Default::default(),
        roots: vec!["src/date.mts".to_string()],
        symbol: "parseDate".to_string(),
        definition: SymbolLocation {
            file: "src/date.mts".to_string(),
            symbol: "parseDate".to_string(),
            line: 1,
            kind: "const",
        },
        exports: vec![SymbolLocation {
            file: "src/date.mts".to_string(),
            symbol: "parseDate".to_string(),
            line: 1,
            kind: "const",
        }],
        production_callers: vec![CallerEntry {
            possible: false,
            file: "src/app.mts".to_string(),
            symbol: Some("run".to_string()),
            depth: 1,
            via: vec!["import"],
        }],
        affected_imports: Default::default(),
        test_callers: vec![CallerEntry {
            possible: false,
            file: "src/date.test.mts".to_string(),
            symbol: None,
            depth: 1,
            via: vec!["test"],
        }],
        suggested_tests: vec![TestSuggestion {
            file: "src/date.test.mts".to_string(),
            depth: 1,
            via: vec!["test"],
        }],
        warnings: vec![],
        unanalyzed: vec![],
    };
    let mut markdown = Vec::new();
    write_report(&report, Format::Md, &mut markdown).unwrap();
    let markdown = String::from_utf8(markdown).unwrap();
    assert!(markdown.contains("# `src/date.mts`"));
    assert!(markdown.contains("`src/app.mts#run`"));
    assert!(markdown.contains("`src/date.test.mts`"));
    let mut human = Vec::new();
    write_report(&report, Format::Human, &mut human).unwrap();
    let human = String::from_utf8(human).unwrap();
    assert!(human.contains("src/app.mts#run"));
    assert!(human.contains("src/date.test.mts"));
}
