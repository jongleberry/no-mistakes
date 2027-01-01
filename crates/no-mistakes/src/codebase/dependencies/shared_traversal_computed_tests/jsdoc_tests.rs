// no-mistakes-disable-file test-correspondence: child module of shared_traversal_computed_tests.rs
use super::*;

#[test]
fn jsdoc_imports_dependents_and_gaps_diagnostics() {
    let base = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/jsdoc-imports");
    let fixture = crate::codebase::ts_resolver::normalize_path(&base.join("fixture"));
    let gaps = crate::codebase::ts_resolver::normalize_path(&base.join("gaps"));
    let run = |root: &PathBuf, file: &str, dir: Dir, rels: &[Rel]| -> Value {
        let args = TraverseArgs {
            files: vec![file.into()],
            root: Some(root.clone()),
            relationships: rels.to_vec(),
            ..Default::default()
        };
        serde_json::from_str(&run_json(args, dir).unwrap()).unwrap()
    };
    let jsdoc_diags = |value: &Value| -> Vec<String> {
        let mut out: Vec<_> = value["diagnostics"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|d| d["kind"] == "jsdoc-import")
            .map(|d| d["file"].as_str().unwrap().replace('\\', "/"))
            .collect();
        out.sort();
        out
    };

    let typed = run(&fixture, "ledger.ts", Dir::Dependents, &[Rel::ImportType]);
    assert_eq!(sorted_paths(&typed), ["inline.cjs", "named.js"]);
    assert_eq!(jsdoc_diags(&typed), Vec::<String>::new());
    let runtime = run(
        &fixture,
        "ledger.ts",
        Dir::Dependents,
        &[Rel::ImportStatic, Rel::ImportDynamic, Rel::ImportRequire],
    );
    assert!(sorted_paths(&runtime).is_empty());

    let forward = run(&gaps, "missing.js", Dir::Deps, &[Rel::ImportType]);
    assert_eq!(jsdoc_diags(&forward), ["missing.js"]);
    assert_eq!(forward["diagnostics"][0]["line"], 8);
    let custom_fwd = run(&gaps, "custom_tag.js", Dir::Deps, &[Rel::ImportType]);
    assert_eq!(jsdoc_diags(&custom_fwd), ["custom_tag.js"]);
    let ws_gap = run(&gaps, "unsupported.jsx", Dir::Deps, &[Rel::Workspace]);
    assert_eq!(jsdoc_diags(&ws_gap), ["unsupported.jsx"]);
    let rev = run(&gaps, "types.ts", Dir::Dependents, &[Rel::ImportType]);
    assert_eq!(
        jsdoc_diags(&rev),
        ["custom_tag.js", "unsupported.jsx", "wrong_ext.js"]
    );
    let rev_runtime = run(&gaps, "types.ts", Dir::Dependents, &[Rel::ImportStatic]);
    assert_eq!(jsdoc_diags(&rev_runtime), Vec::<String>::new());

    let stale = crate::codebase::ts_resolver::normalize_path(&base.join("stale-only"));
    let unrelated = run(&stale, "unrelated.ts", Dir::Dependents, &[Rel::ImportType]);
    assert_eq!(jsdoc_diags(&unrelated), Vec::<String>::new());
}

#[test]
fn jsdoc_workspace_lazy_walk_and_forms_symbol_edges() {
    let base = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/jsdoc-imports");
    let ws = crate::codebase::ts_resolver::normalize_path(&base.join("workspace"));
    let ws_args = TraverseArgs {
        files: vec!["packages/app/index.js".into()],
        root: Some(ws.clone()),
        relationships: vec![Rel::ImportType],
        ..Default::default()
    };
    let ws_type_only: Value = serde_json::from_str(&run_json(ws_args, Dir::Deps).unwrap()).unwrap();
    assert!(
        ws_type_only["diagnostics"]
            .as_array()
            .unwrap()
            .iter()
            .all(|d| d["kind"] != "jsdoc-import"),
        "{ws_type_only}"
    );
    let ws_val: Value = serde_json::from_str(
        &run_json(
            TraverseArgs {
                files: vec!["packages/app/index.js".into()],
                root: Some(ws),
                relationships: vec![Rel::ImportType, Rel::Workspace],
                ..Default::default()
            },
            Dir::Deps,
        )
        .unwrap(),
    )
    .unwrap();
    assert!(
        sorted_paths(&ws_val).contains(&"packages/ledger/index.d.ts".to_string()),
        "{ws_val}"
    );
    assert!(
        ws_val["diagnostics"]
            .as_array()
            .unwrap()
            .iter()
            .all(|d| d["kind"] != "jsdoc-import"),
        "{ws_val}"
    );

    let forms = crate::codebase::ts_resolver::normalize_path(&base.join("forms/with-comments"));
    let user_args = TraverseArgs {
        files: vec!["packages/pkg-a/user-model.js#default".into()],
        root: Some(forms.clone()),
        include_symbols: true,
        depth: Some(1),
        ..Default::default()
    };
    let user_val: Value =
        serde_json::from_str(&run_json(user_args, Dir::Dependents).unwrap()).unwrap();
    assert!(
        user_val["files"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|e| e["file"].as_str())
            .any(|f| f == "packages/pkg-a/forms.js"),
        "inline JSDoc type must not overwrite real User import: {user_val}"
    );

    let types_args = TraverseArgs {
        files: vec!["packages/pkg-a/types.ts".into()],
        root: Some(forms.clone()),
        relationships: vec![Rel::ImportType],
        depth: Some(1),
        ..Default::default()
    };
    let types_val: Value =
        serde_json::from_str(&run_json(types_args, Dir::Dependents).unwrap()).unwrap();
    assert_eq!(sorted_paths(&types_val), ["packages/pkg-a/forms.js"]);

    let shared_args = TraverseArgs {
        files: vec!["packages/pkg-b/shared.ts".into()],
        root: Some(forms),
        relationships: vec![Rel::ImportType],
        depth: Some(1),
        ..Default::default()
    };
    let shared_val: Value =
        serde_json::from_str(&run_json(shared_args, Dir::Dependents).unwrap()).unwrap();
    assert_eq!(sorted_paths(&shared_val), ["packages/pkg-a/stale.js"]);
}

#[test]
fn jsdoc_type_fallbacks_leave_runtime_imports_unresolved() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/jsdoc-imports/type-fallbacks");
    let args = TraverseArgs {
        files: vec!["src/index.d.ts".into(), "src/options.ts".into()],
        root: Some(crate::codebase::ts_resolver::normalize_path(&root)),
        ..Default::default()
    };
    let report: Value = serde_json::from_str(&run_json(args, Dir::Dependents).unwrap()).unwrap();
    assert_eq!(sorted_paths(&report), ["hooks/inline.js", "hooks/read.js"]);
    assert_eq!(report["diagnostics"], serde_json::json!([]));
}
