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
    let forms_jsdoc: Vec<_> = forms_deps["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|d| d["kind"] == "jsdoc-import")
        .collect();
    assert!(forms_jsdoc.is_empty(), "{forms_deps}");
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
