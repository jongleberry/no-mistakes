use super::SkippedImportProbe;
use crate::cli::Format;
use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::dependencies::graph::GraphBuildPlan;
use crate::codebase::dependencies::{
    collect_and_filter_entries_shared, Direction, SharedTraversalContext, TraverseArgs,
    TraverseProjection,
};
use crate::diagnostics::InvocationObserver;
use std::path::{Path, PathBuf};

fn repository(name: &str) -> (tempfile::TempDir, PathBuf) {
    let source = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis")
        .join(name)
        .join("fixture");
    let copy = crate::test_support::materialize_saved_fixture(&source);
    let root = crate::codebase::ts_resolver::normalize_path(&copy.path().canonicalize().unwrap());
    crate::test_support::git_init(&root);
    crate::test_support::git_add_all(&root);
    (copy, root)
}

fn context(root: &Path) -> (SharedTraversalContext, std::sync::Arc<InvocationObserver>) {
    let observer = InvocationObserver::new(true);
    let session = AnalysisSession::new(Some(observer.clone()));
    let shared = SharedTraversalContext::prepare_with_session(
        root.to_path_buf(),
        None,
        None,
        GraphBuildPlan::all().with_symbols(true),
        session,
    )
    .unwrap();
    (shared, observer)
}

fn args(root: &Path, entry: &str) -> TraverseArgs {
    TraverseArgs {
        files: vec![PathBuf::from(entry)],
        file_symbols: Vec::new(),
        file_entrypoints_are_structured: Vec::new(),
        root: Some(root.to_path_buf()),
        tsconfig: None,
        depth: None,
        filters: Vec::new(),
        target_modules: Vec::new(),
        tests: Vec::new(),
        relationships: Vec::new(),
        include_symbols: false,
        format: Some(Format::Json),
        json: false,
        candidate_include: Vec::new(),
        candidate_exclude: Vec::new(),
        projection: TraverseProjection::Graph,
        timings: false,
    }
}

fn files(
    shared: &mut SharedTraversalContext,
    args: &TraverseArgs,
    direction: Direction,
) -> Vec<String> {
    let root = shared.root().to_path_buf();
    let result = collect_and_filter_entries_shared(args, direction, &root, shared).unwrap();
    let mut files: Vec<String> = result
        .file_paths()
        .map(|path| crate::codebase::ts_source::relative_slash_path(&root, path))
        .collect();
    files.sort();
    files.dedup();
    files
}

fn query(root: &Path, entry: &str, direction: Direction) -> Vec<String> {
    files(&mut context(root).0, &args(root, entry), direction)
}

const DEPENDENTS_OF_CONFIG: &[&str] = &[
    "src/build/index.ts",
    "src/chain.ts",
    "src/cli.ts",
    "src/fixtures/first.ts",
    "src/fixtures/second.ts",
    "test/fixtures/value.ts",
    "test/value.test.ts",
];

#[test]
fn imported_skipped_files_join_both_directions() {
    let (_copy, root) = repository("imported-skipped-files");

    // Nothing unimported, configured out or ignored is in the list.
    for entry in ["src/config.ts", "src/config.ts#read"] {
        assert_eq!(
            query(&root, entry, Direction::Dependents),
            DEPENDENTS_OF_CONFIG,
            "{entry}"
        );
    }
    for (entry, expected) in [
        ("src/cli.ts", &["src/build/index.ts", "src/config.ts"][..]),
        (
            "src/chain.ts",
            &[
                "src/config.ts",
                "src/fixtures/first.ts",
                "src/fixtures/second.ts",
            ],
        ),
        (
            "test/value.test.ts",
            &["src/config.ts", "test/fixtures/value.ts"],
        ),
        ("src/excluded.ts", &[]),
    ] {
        assert_eq!(query(&root, entry, Direction::Deps), expected, "{entry}");
    }
}

#[test]
fn a_package_import_with_a_source_target_does_not_move_to_the_admitted_dist() {
    let (_copy, root) = repository("imported-skipped-files");

    // `src/uses-dist.ts` admits the dist file; the package import stays put.
    for (entry, expected) in [
        ("src/uses-lib.ts", "packages/lib/src/index.ts"),
        ("src/uses-dist.ts", "packages/lib/dist/index.js"),
        ("src/uses-built.ts", "packages/built/dist/index.js"),
    ] {
        assert_eq!(query(&root, entry, Direction::Deps), [expected], "{entry}");
    }
}

#[test]
fn an_import_only_walk_follows_skipped_files_with_and_without_bounds() {
    let (_copy, root) = repository("imported-skipped-files");
    let mut import_only = args(&root, "src/chain.ts");
    import_only.relationships = vec![crate::codebase::dependencies::RelationshipArg::Import];
    let expected = [
        "src/config.ts",
        "src/fixtures/first.ts",
        "src/fixtures/second.ts",
    ];

    assert_eq!(
        files(&mut context(&root).0, &import_only, Direction::Deps),
        expected
    );
    import_only.candidate_include = vec!["src/chain.ts".to_string()];
    assert_eq!(
        files(&mut context(&root).0, &import_only, Direction::Deps),
        expected
    );
}

#[test]
fn a_later_explicit_root_keeps_the_admitted_files() {
    let (_copy, root) = repository("imported-skipped-files");
    let (mut shared, _) = context(&root);
    let cli = args(&root, "src/cli.ts");
    let expected = ["src/build/index.ts", "src/config.ts"];
    assert_eq!(files(&mut shared, &cli, Direction::Deps), expected);

    let named = args(&root, "src/fixtures/unimported-leaf.ts");
    assert_eq!(
        files(&mut shared, &named, Direction::Deps),
        ["src/config.ts"]
    );
    assert_eq!(files(&mut shared, &cli, Direction::Deps), expected);
}

#[test]
fn only_a_repository_with_skipped_sources_probes_imports() {
    let simple = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/tests-impact-symbol/fixture");
    let simple = crate::codebase::ts_resolver::normalize_path(&simple);
    let (mut shared, observer) = context(&simple);
    files(
        &mut shared,
        &args(&simple, "utils.mts"),
        Direction::Dependents,
    );
    let work = observer.snapshot().work;
    assert!(
        !work.contains_key("graph.skipped_import_probes"),
        "{work:?}"
    );

    // A skipped file that nothing imports is looked for and not admitted.
    let (_copy, root) = repository("skipped-files");
    let (mut shared, observer) = context(&root);
    files(
        &mut shared,
        &args(&root, "src/source.mts"),
        Direction::Dependents,
    );
    let work = observer.snapshot().work;
    assert!(work.contains_key("graph.skipped_import_probes"), "{work:?}");
    assert!(
        !work.contains_key("graph.skipped_files_admitted"),
        "{work:?}"
    );

    let (_copy, root) = repository("imported-skipped-files");
    let (mut shared, observer) = context(&root);
    files(
        &mut shared,
        &args(&root, "src/config.ts"),
        Direction::Dependents,
    );
    // Six files under `build`, `dist` and `fixtures` are imported.
    assert_eq!(observer.snapshot().work["graph.skipped_files_admitted"], 6);
}

#[test]
fn a_universe_without_skipped_sources_is_left_alone() {
    let session = AnalysisSession::disabled();
    let tsconfig = crate::codebase::ts_resolver::TsConfig::default();
    let workspace = crate::codebase::workspace_resolution::IndexedWorkspaceMap::default();
    let mut files = crate::codebase::dependencies::graph::GraphFiles::from_files(Vec::new());
    let probe = SkippedImportProbe {
        tsconfig: &tsconfig,
        tsconfig_catalog: None,
        workspace: &workspace,
        import_resolution_cache: None,
        session: &session,
    };

    assert!(!files.admit_skipped_imports(probe, &mut Default::default(), |_| {
        Default::default()
    }));
}
