fn cedar_filters_root() -> PathBuf {
    crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/importers/cedar-filters"),
    )
}

fn cedar_query(
    file: &str,
    direction: Direction,
    relationships: Vec<RelationshipArg>,
    depth: Option<usize>,
) -> Value {
    let args = TraverseArgs {
        files: vec![file.into()],
        root: Some(cedar_filters_root()),
        relationships,
        depth,
        ..Default::default()
    };
    serde_json::from_str(&run_json(args, direction).unwrap()).unwrap()
}

fn computed_diagnostics(value: &Value) -> Vec<(String, Option<u64>)> {
    let mut out = value["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|diag| diag["kind"] == "computed-import")
        .map(|diag| {
            let file = diag["file"].as_str().unwrap().replace('\\', "/");
            (file, diag["line"].as_u64())
        })
        .collect::<Vec<_>>();
    out.sort();
    out
}

#[test]
fn computed_import_filters_warn_for_workspace_relationships() {
    let ws = vec![RelationshipArg::Workspace];
    assert_eq!(
        computed_diagnostics(&cedar_query(
            "packages/harbor/dynamic.ts",
            Direction::Deps,
            ws.clone(),
            Some(1),
        )),
        vec![("packages/harbor/dynamic.ts".to_owned(), Some(1))]
    );
    assert_eq!(
        computed_diagnostics(&cedar_query(
            "packages/harbor/require.cjs",
            Direction::Deps,
            ws.clone(),
            Some(1),
        )),
        vec![("packages/harbor/require.cjs".to_owned(), Some(1))]
    );
    let reverse = cedar_query("packages/lantern/index.ts", Direction::Dependents, ws.clone(), None);
    assert_eq!(sorted_graph_paths(&reverse), ["packages/harbor/static.ts"]);
    assert_eq!(
        computed_diagnostics(&reverse),
        vec![
            ("packages/harbor/dynamic.ts".to_owned(), Some(1)),
            ("packages/harbor/require.cjs".to_owned(), Some(1)),
        ]
    );
    for silent in [
        "packages/harbor/relative.ts",
        "packages/harbor/glob.ts",
        "packages/harbor/created.mts",
    ] {
        assert_eq!(
            computed_diagnostics(&cedar_query(silent, Direction::Deps, ws.clone(), Some(1))),
            vec![],
            "{silent}"
        );
    }
    assert_eq!(
        computed_diagnostics(&cedar_query("cedar-external", Direction::Dependents, ws, None)),
        vec![]
    );
}

#[test]
fn computed_import_filters_warn_for_route_import_relationships() {
    let route = vec![RelationshipArg::RouteImport];
    assert_eq!(
        computed_diagnostics(&cedar_query(
            "packages/harbor/dynamic.ts",
            Direction::Deps,
            route.clone(),
            Some(1),
        )),
        vec![("packages/harbor/dynamic.ts".to_owned(), Some(1))]
    );
    assert_eq!(
        computed_diagnostics(&cedar_query(
            "packages/harbor/relative.ts",
            Direction::Deps,
            route.clone(),
            Some(1),
        )),
        vec![("packages/harbor/relative.ts".to_owned(), Some(1))]
    );
    assert_eq!(
        computed_diagnostics(&cedar_query(
            "packages/lantern/index.ts",
            Direction::Dependents,
            route.clone(),
            None,
        )),
        vec![("packages/harbor/dynamic.ts".to_owned(), Some(1))]
    );
    assert_eq!(
        computed_diagnostics(&cedar_query(
            "packages/harbor/static.ts",
            Direction::Dependents,
            route.clone(),
            None,
        )),
        vec![
            ("packages/harbor/dynamic.ts".to_owned(), Some(1)),
            ("packages/harbor/relative.ts".to_owned(), Some(1)),
        ]
    );
    for silent in [
        "packages/harbor/require.cjs",
        "packages/harbor/created.mts",
        "packages/harbor/glob.ts",
    ] {
        assert_eq!(
            computed_diagnostics(&cedar_query(
                silent,
                Direction::Deps,
                route.clone(),
                Some(1),
            )),
            vec![],
            "{silent}"
        );
    }
    assert_eq!(
        computed_diagnostics(&cedar_query(
            "cedar-external",
            Direction::Dependents,
            route,
            None,
        )),
        vec![]
    );
}

#[test]
fn computed_import_filters_warn_for_created_require_and_stay_silent_when_unrelated() {
    let req = vec![RelationshipArg::ImportRequire];
    assert_eq!(
        computed_diagnostics(&cedar_query(
            "packages/harbor/created.mts",
            Direction::Deps,
            vec![],
            Some(1),
        )),
        vec![("packages/harbor/created.mts".to_owned(), None)]
    );
    assert_eq!(
        computed_diagnostics(&cedar_query(
            "packages/harbor/created.mts",
            Direction::Deps,
            req.clone(),
            Some(1),
        )),
        vec![("packages/harbor/created.mts".to_owned(), None)]
    );
    assert_eq!(
        computed_diagnostics(&cedar_query(
            "packages/harbor/created.mts",
            Direction::Deps,
            req.clone(),
            Some(0),
        )),
        vec![]
    );
    assert_eq!(
        computed_diagnostics(&cedar_query(
            "packages/harbor/entry.ts",
            Direction::Deps,
            vec![],
            Some(1),
        )),
        vec![]
    );
    assert_eq!(
        computed_diagnostics(&cedar_query(
            "packages/harbor/entry.ts",
            Direction::Deps,
            vec![],
            Some(2),
        )),
        vec![("packages/harbor/created.mts".to_owned(), None)]
    );
    assert_eq!(
        computed_diagnostics(&cedar_query(
            "packages/lantern/index.ts",
            Direction::Dependents,
            req.clone(),
            None,
        )),
        vec![
            ("packages/harbor/created.mts".to_owned(), None),
            ("packages/harbor/require.cjs".to_owned(), Some(1)),
        ]
    );
    assert_eq!(
        computed_diagnostics(&cedar_query(
            "cedar-external",
            Direction::Dependents,
            req.clone(),
            None,
        )),
        vec![
            ("packages/harbor/created.mts".to_owned(), None),
            ("packages/harbor/require.cjs".to_owned(), Some(1)),
        ]
    );
    assert_eq!(
        computed_diagnostics(&cedar_query(
            "packages/harbor/created.mts",
            Direction::Dependents,
            req.clone(),
            None,
        )),
        vec![("packages/harbor/require.cjs".to_owned(), Some(1))]
    );
    for silent in [
        "packages/harbor/created-lookup.mts",
        "packages/harbor/resolve.cjs",
    ] {
        assert_eq!(
            computed_diagnostics(&cedar_query(silent, Direction::Deps, req.clone(), Some(1))),
            vec![],
            "{silent}"
        );
    }
    let dyn_only = vec![RelationshipArg::ImportDynamic];
    assert_eq!(
        computed_diagnostics(&cedar_query(
            "packages/harbor/created.mts",
            Direction::Deps,
            dyn_only.clone(),
            Some(1),
        )),
        vec![]
    );
    assert_eq!(
        computed_diagnostics(&cedar_query(
            "packages/harbor/glob.ts",
            Direction::Deps,
            dyn_only,
            Some(1),
        )),
        vec![("packages/harbor/glob.ts".to_owned(), Some(1))]
    );
    for rel in [
        RelationshipArg::ImportStatic,
        RelationshipArg::ImportType,
        RelationshipArg::Call,
    ] {
        for file in [
            "packages/harbor/dynamic.ts",
            "packages/harbor/require.cjs",
            "packages/harbor/created.mts",
        ] {
            assert_eq!(
                computed_diagnostics(&cedar_query(file, Direction::Deps, vec![rel], Some(1))),
                vec![],
                "{rel:?} deps {file}"
            );
        }
        assert_eq!(
            computed_diagnostics(&cedar_query(
                "packages/lantern/index.ts",
                Direction::Dependents,
                vec![rel],
                None,
            )),
            vec![],
            "{rel:?} dependents"
        );
    }
}
