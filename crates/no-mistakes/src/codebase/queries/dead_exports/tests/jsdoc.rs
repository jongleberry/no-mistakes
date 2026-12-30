// no-mistakes-disable-file test-correspondence: child module of dead_exports/tests.rs
use super::*;

#[test]
fn jsdoc_imports_fixture_and_gaps() {
    let fixture = compute(&DeadExportsArgs {
        file: PathBuf::from("ledger.ts"),
        names: Vec::new(),
        root: Some(named_fixture("jsdoc-imports")),
        tsconfig: None,
        format: None,
        json: false,
    })
    .unwrap();
    assert!(!fixture.diagnostics.is_partial());
    let credit = fixture.results.iter().find(|r| r.name == "Credit").unwrap();
    let dormant = fixture
        .results
        .iter()
        .find(|r| r.name == "Dormant")
        .unwrap();
    assert!(credit.referenced);
    assert_eq!(credit.importer_count, 2);
    assert!(!dormant.referenced);
    assert_eq!(dormant.importer_count, 0);

    let gaps_root = crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/codebase-analysis/jsdoc-imports/gaps"),
    );
    let gaps = compute(&DeadExportsArgs {
        file: PathBuf::from("types.ts"),
        names: Vec::new(),
        root: Some(gaps_root.clone()),
        tsconfig: None,
        format: None,
        json: false,
    })
    .unwrap();
    assert!(gaps.diagnostics.is_partial());
    let value = serde_json::to_value(&gaps.diagnostics).unwrap();
    let mut incomplete: Vec<_> = value["incompleteFiles"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| {
            (
                entry["file"].as_str().unwrap().replace('\\', "/"),
                entry["reason"].as_str().unwrap().to_string(),
                entry["message"].as_str().unwrap().to_string(),
            )
        })
        .collect();
    incomplete.sort_by(|a, b| a.0.cmp(&b.0));
    let summary: Vec<_> = incomplete
        .iter()
        .map(|(f, r, _)| (f.as_str(), r.as_str()))
        .collect();
    assert_eq!(
        summary,
        vec![
            ("custom_tag.js", "jsdoc-import"),
            ("unsupported.jsx", "jsdoc-import"),
            ("wrong_ext.js", "jsdoc-import"),
        ]
    );
    let unsupported_msg = &incomplete[1].2;
    assert!(
        unsupported_msg.contains("import(path).Entry"),
        "{unsupported_msg}"
    );
    assert!(!unsupported_msg.contains("type T ="), "{unsupported_msg}");
}

#[test]
fn jsdoc_stale_only_leaves_unrelated_queries_complete() {
    let root = crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/codebase-analysis/jsdoc-imports/stale-only"),
    );
    let dead = compute(&DeadExportsArgs {
        file: PathBuf::from("unrelated.ts"),
        names: Vec::new(),
        root: Some(root.clone()),
        tsconfig: None,
        format: None,
        json: false,
    })
    .unwrap();
    assert!(!dead.diagnostics.is_partial());

    let exports_json = crate::codebase::queries::exports_of::run_json(
        crate::codebase::queries::exports_of::ExportsOfArgs {
            file: PathBuf::from("unrelated.ts"),
            no_importers: false,
            root: Some(root.clone()),
            tsconfig: None,
            format: None,
            json: false,
        },
    )
    .unwrap();
    let exports_val: serde_json::Value = serde_json::from_str(&exports_json).unwrap();
    assert_eq!(exports_val["partial"], false);

    let importers_json = crate::codebase::queries::importers::run_json(
        crate::codebase::queries::importers::ImportersArgs {
            file: PathBuf::from("unrelated.ts"),
            tests: false,
            root: Some(root),
            tsconfig: None,
            format: None,
            json: false,
        },
    )
    .unwrap();
    let importers_val: serde_json::Value = serde_json::from_str(&importers_json).unwrap();
    assert_eq!(importers_val["partial"], false);
}

#[test]
fn jsdoc_importers_tests_preserves_gaps() {
    let root = crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/codebase-analysis/jsdoc-imports/gaps"),
    );
    let without = crate::codebase::queries::importers::run_json(
        crate::codebase::queries::importers::ImportersArgs {
            file: PathBuf::from("types.ts"),
            tests: false,
            root: Some(root.clone()),
            tsconfig: None,
            format: None,
            json: false,
        },
    )
    .unwrap();
    let with_tests = crate::codebase::queries::importers::run_json(
        crate::codebase::queries::importers::ImportersArgs {
            file: PathBuf::from("types.ts"),
            tests: true,
            root: Some(root),
            tsconfig: None,
            format: None,
            json: false,
        },
    )
    .unwrap();
    let a: serde_json::Value = serde_json::from_str(&without).unwrap();
    let b: serde_json::Value = serde_json::from_str(&with_tests).unwrap();
    assert_eq!(a["partial"], true);
    assert_eq!(b["partial"], true);
    assert_eq!(a["incompleteFiles"], b["incompleteFiles"]);
}

#[test]
fn jsdoc_forms_and_workspace_exports() {
    let forms_root = crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/codebase-analysis/jsdoc-imports/forms/with-comments"),
    );
    let ledger = compute(&DeadExportsArgs {
        file: PathBuf::from("packages/pkg-a/ledger.ts"),
        names: Vec::new(),
        root: Some(forms_root.clone()),
        tsconfig: None,
        format: None,
        json: false,
    })
    .unwrap();
    assert!(!ledger.results.is_empty());
    for row in &ledger.results {
        if row.name == "Dormant" {
            assert!(!row.referenced, "Dormant must stay dead");
        } else {
            assert!(row.referenced, "{} must be referenced", row.name);
        }
    }
    let ns_ledger = compute(&DeadExportsArgs {
        file: PathBuf::from("packages/pkg-a/ns-ledger.ts"),
        names: Vec::new(),
        root: Some(forms_root.clone()),
        tsconfig: None,
        format: None,
        json: false,
    })
    .unwrap();
    assert!(
        ns_ledger
            .results
            .iter()
            .find(|r| r.name == "MultiNsTarget")
            .unwrap()
            .referenced
    );
    let forms_deps: serde_json::Value = serde_json::from_str(
        &crate::codebase::dependencies::run_json(
            crate::codebase::dependencies::TraverseArgs {
                files: vec!["packages/pkg-a/forms.js".into()],
                root: Some(forms_root.clone()),
                relationships: vec![crate::codebase::dependencies::RelationshipArg::ImportType],
                ..Default::default()
            },
            crate::codebase::Direction::Deps,
        )
        .unwrap(),
    )
    .unwrap();
    assert!(
        forms_deps["diagnostics"]
            .as_array()
            .unwrap()
            .iter()
            .all(|d| d["kind"] != "jsdoc-import"),
        "{forms_deps}"
    );
    let types = compute(&DeadExportsArgs {
        file: PathBuf::from("packages/pkg-a/types.ts"),
        names: Vec::new(),
        root: Some(forms_root),
        tsconfig: None,
        format: None,
        json: false,
    })
    .unwrap();
    assert!(
        types
            .results
            .iter()
            .find(|r| r.name == "User")
            .unwrap()
            .referenced
    );
    assert!(
        !types
            .results
            .iter()
            .find(|r| r.name == "Unused")
            .unwrap()
            .referenced
    );

    let ws_root = crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/codebase-analysis/jsdoc-imports/workspace"),
    );
    let ws = compute(&DeadExportsArgs {
        file: PathBuf::from("packages/ledger/index.d.ts"),
        names: Vec::new(),
        root: Some(ws_root),
        tsconfig: None,
        format: None,
        json: false,
    })
    .unwrap();
    assert!(
        !ws.diagnostics.is_partial(),
        "{:?}",
        serde_json::to_value(&ws.diagnostics)
    );
    assert!(
        ws.results
            .iter()
            .find(|r| r.name == "Credit")
            .unwrap()
            .referenced
    );
    assert!(
        !ws.results
            .iter()
            .find(|r| r.name == "Unused")
            .unwrap()
            .referenced
    );
}

#[test]
fn jsdoc_matrix_valid_and_gaps() {
    let base = crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/codebase-analysis/jsdoc-imports/matrix"),
    );
    let valid_root = base.join("valid");
    let valid = compute(&DeadExportsArgs {
        file: PathBuf::from("targets.ts"),
        names: Vec::new(),
        root: Some(valid_root.clone()),
        tsconfig: None,
        format: None,
        json: false,
    })
    .unwrap();
    assert!(
        !valid.diagnostics.is_partial(),
        "{:?}",
        serde_json::to_value(&valid.diagnostics)
    );
    let mut got: Vec<_> = valid
        .results
        .iter()
        .map(|r| (r.name.as_str(), r.referenced))
        .collect();
    got.sort_by_key(|(name, _)| *name);
    let mut expected = vec![
        ("ArrayAngle", true),
        ("Braced", true),
        ("DefaultTarget", true),
        ("Dormant", false),
        ("DotQ", true),
        ("FnArg", true),
        ("FnRet", true),
        ("InlineWith", true),
        ("InnerAngle", true),
        ("Named", true),
        ("NamedAlias", true),
        ("NestedInner", true),
        ("NestedOuter", true),
        ("NextLineDesc", true),
        ("NextLineParenDesc", true),
        ("OuterAngle", true),
        ("PostfixBang", true),
        ("PostfixEq", true),
        ("PostfixQ", true),
        ("PostfixQEq", true),
        ("PrefixBang", true),
        ("PrefixQ", true),
        ("PrefixRest", true),
        ("SameLineDesc", true),
        ("StarArg", true),
        ("StarProp", true),
        ("TypeofTarget", true),
        ("UnbracedEnum", true),
        ("UnbracedNestedEnum", true),
        ("UnbracedNestedThis", true),
        ("UnbracedNestedType", true),
        ("UnbracedThis", true),
        ("UnbracedType", true),
        ("UnbracedTypeof", true),
        ("UnionLeft", true),
        ("UnionRight", true),
        ("WithClause", true),
        ("WithClauseDesc", true),
        ("Wrapped", true),
    ];
    expected.sort_by_key(|(name, _)| *name);
    assert_eq!(got, expected);

    let ns = compute(&DeadExportsArgs {
        file: PathBuf::from("ns-target.ts"),
        names: Vec::new(),
        root: Some(valid_root.clone()),
        tsconfig: None,
        format: None,
        json: false,
    })
    .unwrap();
    assert!(!ns.diagnostics.is_partial());
    let mut ns_rows: Vec<_> = ns
        .results
        .iter()
        .map(|entry| (entry.name.as_str(), entry.referenced))
        .collect();
    ns_rows.sort_by_key(|(name, _)| *name);
    assert_eq!(
        ns_rows,
        vec![
            ("NamespaceAngle", true),
            ("NamespaceGeneric", true),
            ("NamespaceIndexed", true),
            ("NamespaceSub", true),
            ("NamespaceTarget", true),
            ("NamespaceTemplate", true),
            ("NamespaceTemplateIndexed", true),
            ("NamespaceTemplateTypeof", true),
            ("NamespaceUnused", false),
        ]
    );

    let whole = compute(&DeadExportsArgs {
        file: PathBuf::from("whole-target.ts"),
        names: Vec::new(),
        root: Some(valid_root.clone()),
        tsconfig: None,
        format: None,
        json: false,
    })
    .unwrap();
    assert!(!whole.diagnostics.is_partial());
    assert_eq!(whole.results.len(), 1);
    assert_eq!(whole.results[0].name, "WholeTarget");
    assert!(whole.results[0].referenced);

    let valid_deps: serde_json::Value = serde_json::from_str(
        &crate::codebase::dependencies::run_json(
            crate::codebase::dependencies::TraverseArgs {
                files: vec!["valid.js".into()],
                root: Some(valid_root),
                relationships: vec![crate::codebase::dependencies::RelationshipArg::ImportType],
                ..Default::default()
            },
            crate::codebase::Direction::Deps,
        )
        .unwrap(),
    )
    .unwrap();
    assert!(
        valid_deps["diagnostics"]
            .as_array()
            .unwrap()
            .iter()
            .all(|d| d["kind"] != "jsdoc-import"),
        "{valid_deps}"
    );

    let gaps = compute(&DeadExportsArgs {
        file: PathBuf::from("targets.ts"),
        names: Vec::new(),
        root: Some(base.join("gaps")),
        tsconfig: None,
        format: None,
        json: false,
    })
    .unwrap();
    assert!(gaps.diagnostics.is_partial());
    let value = serde_json::to_value(&gaps.diagnostics).unwrap();
    let mut rows: Vec<_> = value["incompleteFiles"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| {
            (
                entry["file"].as_str().unwrap().replace('\\', "/"),
                entry["reason"].as_str().unwrap().to_string(),
                entry["message"].as_str().unwrap().to_string(),
            )
        })
        .collect();
    rows.sort_by(|a, b| a.0.cmp(&b.0));
    let expected_gaps = vec![
        (
            "broken_import.js".to_string(),
            "jsdoc-import".to_string(),
            "Unsupported JSDoc type import on line 1: { broken from \"./targets.js\"".to_string(),
        ),
        (
            "custom_tag.js".to_string(),
            "jsdoc-import".to_string(),
            "Unsupported JSDoc type import on line 1: import(\"./targets.js\").Entry".to_string(),
        ),
        (
            "dynamic.js".to_string(),
            "jsdoc-import".to_string(),
            "Unsupported JSDoc type import on line 1: import(path).Entry".to_string(),
        ),
        (
            "namespace_template_gap.js".to_string(),
            "jsdoc-import".to_string(),
            "Unsupported JSDoc type import on line 2: Array.<`id-${t.TemplateGap}`>".to_string(),
        ),
        (
            "side_effect_import.js".to_string(),
            "jsdoc-import".to_string(),
            "Unsupported JSDoc type import on line 1: \"./targets.js\"".to_string(),
        ),
        (
            "template_literal.js".to_string(),
            "jsdoc-import".to_string(),
            "Unsupported JSDoc type import on line 1: `prefix-${import(\"./targets.js\").TemplateGap}`".to_string(),
        ),
        (
            "unbraced_dynamic.js".to_string(),
            "jsdoc-import".to_string(),
            "Unsupported JSDoc type import on line 1: import(path).Entry".to_string(),
        ),
        (
            "unbraced_nested_dynamic.js".to_string(),
            "jsdoc-import".to_string(),
            "Unsupported JSDoc type import on line 1: Array<import(path).Entry>".to_string(),
        ),
        (
            "unclosed.js".to_string(),
            "jsdoc-import".to_string(),
            "Unsupported JSDoc type import on line 1: {import(\"./targets.js\").Entry".to_string(),
        ),
    ];
    assert_eq!(rows, expected_gaps);
}
