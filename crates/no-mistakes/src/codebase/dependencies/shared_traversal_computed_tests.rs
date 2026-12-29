use super::{run_json, Direction as Dir, RelationshipArg as Rel, TraverseArgs};
use serde_json::Value;
use std::path::PathBuf;

fn cedar_root() -> PathBuf {
    crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/importers/cedar-filters"),
    )
}

fn query(file: &str, dir: Dir, rels: &[Rel], depth: Option<usize>) -> Value {
    let args = TraverseArgs {
        files: vec![file.into()],
        root: Some(cedar_root()),
        relationships: rels.to_vec(),
        depth,
        ..Default::default()
    };
    serde_json::from_str(&run_json(args, dir).unwrap()).unwrap()
}

fn diag(file: &str, dir: Dir, rels: &[Rel], depth: Option<usize>) -> Vec<(String, Option<u64>)> {
    computed_diags(&query(file, dir, rels, depth))
}

fn computed_diags(value: &Value) -> Vec<(String, Option<u64>)> {
    let mut out: Vec<_> = value["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|d| d["kind"] == "computed-import")
        .map(|d| {
            let file = d["file"].as_str().unwrap().replace('\\', "/");
            (file, d["line"].as_u64())
        })
        .collect();
    out.sort();
    out
}

fn sorted_paths(value: &Value) -> Vec<String> {
    let mut paths: Vec<_> = value["files"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|e| e["path"].as_str().map(str::to_owned))
        .collect();
    paths.sort();
    paths.dedup();
    paths
}

const DYNAMIC: &str = "packages/harbor/dynamic.ts";
const REQUIRE: &str = "packages/harbor/require.cjs";
const CREATED: &str = "packages/harbor/created.mts";
const RELATIVE: &str = "packages/harbor/relative.ts";
const GLOB: &str = "packages/harbor/glob.ts";
const LANTERN: &str = "packages/lantern/index.ts";

#[test]
fn computed_import_filters_warn_for_workspace_relationships() {
    let ws = [Rel::Workspace];
    let hit = |f: &str| vec![(f.to_string(), Some(1))];
    assert_eq!(diag(DYNAMIC, Dir::Deps, &ws, Some(1)), hit(DYNAMIC));
    assert_eq!(diag(REQUIRE, Dir::Deps, &ws, Some(1)), hit(REQUIRE));
    let reverse = query(LANTERN, Dir::Dependents, &ws, None);
    assert_eq!(sorted_paths(&reverse), ["packages/harbor/static.ts"]);
    assert_eq!(
        computed_diags(&reverse),
        vec![(DYNAMIC.into(), Some(1)), (REQUIRE.into(), Some(1))]
    );
    for silent in [RELATIVE, GLOB, CREATED] {
        assert_eq!(diag(silent, Dir::Deps, &ws, Some(1)), vec![], "{silent}");
    }
    assert_eq!(diag("cedar-external", Dir::Dependents, &ws, None), vec![]);
    assert!(super::computed_module_match("@cedar/${}", "@cedar/lantern"));
    assert!(!super::computed_module_match(
        "@cedar/${}",
        "@other/lantern"
    ));
}

#[test]
fn computed_import_filters_warn_for_route_import_relationships() {
    let route = [Rel::RouteImport];
    let hit = |f: &str| vec![(f.to_string(), Some(1))];
    assert_eq!(diag(DYNAMIC, Dir::Deps, &route, Some(1)), hit(DYNAMIC));
    assert_eq!(diag(RELATIVE, Dir::Deps, &route, Some(1)), hit(RELATIVE));
    assert_eq!(diag(LANTERN, Dir::Dependents, &route, None), hit(DYNAMIC));
    assert_eq!(
        diag("packages/harbor/static.ts", Dir::Dependents, &route, None),
        vec![(DYNAMIC.into(), Some(1)), (RELATIVE.into(), Some(1))]
    );
    for silent in [REQUIRE, CREATED, GLOB] {
        assert_eq!(diag(silent, Dir::Deps, &route, Some(1)), vec![], "{silent}");
    }
    assert_eq!(
        diag("cedar-external", Dir::Dependents, &route, None),
        vec![]
    );
}

#[test]
fn computed_import_filters_warn_for_created_require_and_stay_silent_when_unrelated() {
    let req = [Rel::ImportRequire];
    let created = vec![(CREATED.to_string(), None)];
    assert_eq!(diag(CREATED, Dir::Deps, &[], Some(1)), created);
    assert_eq!(diag(CREATED, Dir::Deps, &req, Some(1)), created);
    assert_eq!(diag(CREATED, Dir::Deps, &req, Some(0)), vec![]);
    assert_eq!(
        diag("packages/harbor/entry.ts", Dir::Deps, &[], Some(1)),
        vec![]
    );
    assert_eq!(
        diag("packages/harbor/entry.ts", Dir::Deps, &[], Some(2)),
        created
    );
    let both = vec![(CREATED.into(), None), (REQUIRE.into(), Some(1))];
    assert_eq!(diag(LANTERN, Dir::Dependents, &req, None), both);
    assert_eq!(diag("cedar-external", Dir::Dependents, &req, None), both);
    let only_req = vec![(REQUIRE.into(), Some(1))];
    assert_eq!(diag(CREATED, Dir::Dependents, &req, None), only_req);
    for silent in [
        "packages/harbor/created-lookup.mts",
        "packages/harbor/resolve.cjs",
    ] {
        assert_eq!(diag(silent, Dir::Deps, &req, Some(1)), vec![], "{silent}");
    }
    let dyn_only = [Rel::ImportDynamic];
    assert_eq!(diag(CREATED, Dir::Deps, &dyn_only, Some(1)), vec![]);
    assert_eq!(
        diag(GLOB, Dir::Deps, &dyn_only, Some(1)),
        vec![(GLOB.into(), Some(1))]
    );
    for rel in [Rel::ImportStatic, Rel::ImportType, Rel::Call] {
        for file in [DYNAMIC, REQUIRE, CREATED] {
            assert_eq!(
                diag(file, Dir::Deps, &[rel], Some(1)),
                vec![],
                "{rel:?} {file}"
            );
        }
        assert_eq!(
            diag(LANTERN, Dir::Dependents, &[rel], None),
            vec![],
            "{rel:?}"
        );
    }
}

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
    let ws_jsdoc: Vec<_> = ws_val["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|d| d["kind"] == "jsdoc-import")
        .collect();
    assert!(ws_jsdoc.is_empty(), "{ws_val}");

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
    let user_files: Vec<_> = user_val["files"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|e| e["file"].as_str())
        .collect();
    assert!(
        user_files.contains(&"packages/pkg-a/forms.js"),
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
