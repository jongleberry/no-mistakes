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
    context_with_config(root, None)
}

fn context_with_config(
    root: &Path,
    config: Option<&str>,
) -> (SharedTraversalContext, std::sync::Arc<InvocationObserver>) {
    let observer = InvocationObserver::new(true);
    let session = AnalysisSession::new(Some(observer.clone()));
    let config_path = config.map(|name| root.join(name));
    let shared = SharedTraversalContext::prepare_with_session(
        root.to_path_buf(),
        None,
        config_path.as_deref(),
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
    files(
        &mut context_with_config(root, Some("follow-build-output.yml")).0,
        &args(root, entry),
        direction,
    )
}

fn run_with_diags(
    shared: &mut SharedTraversalContext,
    args: &TraverseArgs,
    direction: Direction,
) -> (
    Vec<String>,
    Vec<crate::codebase::ts_resolver::TsConfigDiagnostic>,
) {
    let root = shared.root().to_path_buf();
    let result = collect_and_filter_entries_shared(args, direction, &root, shared).unwrap();
    let mut files: Vec<String> = result
        .file_paths()
        .map(|path| crate::codebase::ts_source::relative_slash_path(&root, path))
        .collect();
    files.sort();
    files.dedup();
    (files, result.diagnostics)
}

#[test]
fn dependency_reports_follow_imports_into_skipped_folders() {
    let (_copy, root) = repository("imported-skipped-files");

    // Nothing unimported, configured out, installed or ignored is listed. The
    // package import of `src/uses-lib.ts` stays on `src` although
    // `src/uses-dist.ts` admits the `dist` file beside it.
    let mut report = Vec::new();
    for (entry, direction) in [
        ("src/config.ts", Direction::Dependents),
        ("src/config.ts#read", Direction::Dependents),
        ("src/cli.ts", Direction::Deps),
        ("src/chain.ts", Direction::Deps),
        ("test/value.test.ts", Direction::Deps),
        ("src/excluded.ts", Direction::Deps),
        ("src/uses-installed.ts", Direction::Deps),
        ("src/uses-alias.ts", Direction::Deps),
        ("src/uses-subpath.ts", Direction::Deps),
        ("src/uses-lib.ts", Direction::Deps),
        ("src/uses-dist.ts", Direction::Deps),
        ("src/uses-built.ts", Direction::Deps),
    ] {
        let command = match direction {
            Direction::Deps => "dependencies",
            Direction::Dependents => "dependents",
        };
        report.push(format!("{command} {entry}"));
        for file in query(&root, entry, direction) {
            report.push(format!("  {file}"));
        }
    }
    insta::assert_snapshot!(report.join("\n"));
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
    let (mut shared, _) = context_with_config(&root, Some("follow-build-output.yml"));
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
    assert!(!work.contains_key("graph.skipped_tier_builds"), "{work:?}");

    // An import-only lazy walk also avoids building the skipped tier when no
    // import can target a skipped folder.
    let (mut shared, observer) = context(&root);
    let mut import_only = args(&root, "src/source.mts");
    import_only.relationships = vec![crate::codebase::dependencies::RelationshipArg::Import];
    files(&mut shared, &import_only, Direction::Deps);
    let work = observer.snapshot().work;
    assert!(!work.contains_key("graph.skipped_tier_builds"), "{work:?}");

    let (_copy, root) = repository("imported-skipped-files");
    let (mut shared, observer) = context_with_config(&root, Some("follow-build-output.yml"));
    files(
        &mut shared,
        &args(&root, "src/config.ts"),
        Direction::Dependents,
    );
    let work = observer.snapshot().work;
    assert_eq!(work["graph.skipped_tier_builds"], 1);
    // Eight files under `build`, `dist` and `fixtures` are imported.
    assert_eq!(work["graph.skipped_files_admitted"], 8);
}

#[test]
fn default_follows_fixtures_and_reports_omitted_build_output_imports() {
    use crate::codebase::ts_resolver::TsConfigDiagnosticKind::BuildOutputImportsSkipped;

    let (_copy, root) = repository("imported-skipped-files");
    let (dep_files, dep_diags) = run_with_diags(
        &mut context(&root).0,
        &args(&root, "src/config.ts"),
        Direction::Dependents,
    );
    assert_eq!(
        dep_files,
        [
            "src/chain.ts",
            "src/fixtures/first.ts",
            "src/fixtures/second.ts",
            "test/fixtures/value.ts",
            "test/value.test.ts"
        ]
    );
    let skip_diags: Vec<_> = dep_diags
        .iter()
        .filter(|d| d.kind == BuildOutputImportsSkipped)
        .collect();
    assert_eq!(skip_diags.len(), 1, "{dep_diags:?}");
    assert!(
        skip_diags[0].detail.starts_with("5 imports "),
        "{}",
        skip_diags[0].detail
    );
    assert!(skip_diags[0]
        .detail
        .contains("filesystem.followBuildOutput: true"));

    let (cli_files, cli_diags) = run_with_diags(
        &mut context(&root).0,
        &args(&root, "src/cli.ts"),
        Direction::Deps,
    );
    assert!(cli_files.is_empty(), "{cli_files:?}");
    let cli_skip: Vec<_> = cli_diags
        .iter()
        .filter(|d| d.kind == BuildOutputImportsSkipped)
        .collect();
    assert_eq!(cli_skip.len(), 1, "{cli_diags:?}");
    assert!(
        cli_skip[0].detail.starts_with("1 import "),
        "{}",
        cli_skip[0].detail
    );

    for clean in ["src/chain.ts", "src/uses-lib.ts", "src/excluded.ts"] {
        let (_, diags) =
            run_with_diags(&mut context(&root).0, &args(&root, clean), Direction::Deps);
        assert!(
            diags.iter().all(|d| d.kind != BuildOutputImportsSkipped),
            "{clean}: unexpected build-output diagnostic {diags:?}"
        );
    }

    // Build-output-only repository builds zero skipped tiers when off and admits
    // build, coverage, dist/fixtures, and target when enabled.
    let (_copy, build_only) = repository("imported-skipped-files-build-only");
    let (mut off_shared, off_observer) = context(&build_only);
    let (off_files, off_diags) = run_with_diags(
        &mut off_shared,
        &args(&build_only, "src/entry.ts"),
        Direction::Deps,
    );
    assert!(off_files.is_empty(), "{off_files:?}");
    assert!(!off_observer
        .snapshot()
        .work
        .contains_key("graph.skipped_tier_builds"));
    let off_skip: Vec<_> = off_diags
        .iter()
        .filter(|d| d.kind == BuildOutputImportsSkipped)
        .collect();
    assert_eq!(off_skip.len(), 1, "{off_diags:?}");
    assert!(
        off_skip[0].detail.starts_with("4 imports "),
        "{}",
        off_skip[0].detail
    );

    let (mut on_shared, on_observer) =
        context_with_config(&build_only, Some("follow-build-output.yml"));
    let (on_files, on_diags) = run_with_diags(
        &mut on_shared,
        &args(&build_only, "src/entry.ts"),
        Direction::Deps,
    );
    assert_eq!(
        on_files,
        [
            "build/out.ts",
            "coverage/report.ts",
            "dist/fixtures/item.ts",
            "src/core.ts",
            "target/artifact.ts"
        ]
    );
    assert_eq!(on_observer.snapshot().work["graph.skipped_tier_builds"], 1);
    assert!(on_diags.iter().all(|d| d.kind != BuildOutputImportsSkipped));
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

    let facts = crate::codebase::ts_source::facts::TsFactMap::default();
    let admitted = files.admit_skipped_imports(probe, &facts, |_| Default::default());
    assert!(admitted.unwrap().is_none());
}

#[test]
fn a_universe_that_admits_nothing_is_probed_once() {
    let (_copy, root) = repository("skipped-files");
    let (mut shared, observer) = context(&root);
    let source = args(&root, "src/source.mts");
    let probes = || observer.snapshot().work["graph.skipped_import_probes"];

    files(&mut shared, &source, Direction::Dependents);
    let first = probes();
    files(&mut shared, &source, Direction::Deps);
    assert_eq!(probes(), first);

    // A named skipped file is a new universe, so its imports are tried.
    let named = args(&root, "fixtures/hidden.mts");
    files(&mut shared, &named, Direction::Deps);
    assert!(probes() > first);
}

#[test]
fn an_expired_deadline_fails_the_request_instead_of_admitting_a_part() {
    let (_copy, root) = repository("imported-skipped-files");
    let (mut shared, _) = context(&root);
    let visible = shared.graph_files().visible_len();
    let error = {
        let _deadline = crate::invocation::install_test_deadline(std::time::Duration::ZERO)
            .expect("test deadline installs");
        shared.ensure_facts().unwrap_err()
    };

    assert_eq!(crate::invocation::timeout_exit_code(&error), Some(124));
    assert_eq!(shared.graph_files().visible_len(), visible);
}

#[test]
fn admittable_skip_dirs_matches_skip_dirs_minus_never_admitted() {
    let mut expected: Vec<&str> = crate::codebase::ts_source::SKIP_DIRS
        .iter()
        .copied()
        .filter(|dir| !crate::codebase::ts_source::NEVER_ADMITTED_DIRS.contains(dir))
        .collect();
    expected.sort_unstable();
    let mut actual = super::super::ADMITTABLE_SKIP_DIRS.to_vec();
    actual.sort_unstable();
    assert_eq!(actual, expected);
}

#[test]
fn prefilter_strips_repo_root_before_checking_skipped_dir_names() {
    let root = Path::new("/srv/build/target/app");
    let masks = crate::codebase::ts_source::skipped_import_candidate_dir_masks(
        root,
        &[],
        false,
        &[
            root.join("src/fixtures/a.ts"),
            root.join("dist/fixtures/b.ts"),
        ],
    );
    let fixtures_bit = super::super::admittable_dir_bit("fixtures");
    let dist_bit = super::super::admittable_dir_bit("dist");
    assert_eq!(masks.admittable, fixtures_bit);
    assert_eq!(masks.withheld_build_output, dist_bit);

    let all_bits = (1u8 << super::super::ADMITTABLE_SKIP_DIRS.len()) - 1;
    assert!(!super::super::path_has_admittable_dir(
        root,
        &root.join("src/app.ts"),
        all_bits
    ));
    assert!(super::super::path_has_admittable_dir(
        root,
        &root.join("src/fixtures/a.ts"),
        all_bits
    ));
}

#[test]
fn paths_prefilter_skips_ordinary_src_aliases_and_keeps_skipped_or_partial() {
    let root = Path::new("/repo");
    let dist_bit = super::super::admittable_dir_bit("dist");
    let tsconfig = |pattern: &str, target: &str| crate::codebase::ts_resolver::TsConfig {
        dir: root.to_path_buf(),
        paths_dir: root.to_path_buf(),
        base_url: None,
        paths: vec![(pattern.to_string(), vec![target.to_string()])],
    };

    let session = AnalysisSession::disabled();
    let src_alias = tsconfig("@app/*", "src/*");
    let filter = super::super::SkippedPreFilter::new(root, dist_bit, &src_alias, None, &session);
    let mut rule = None;
    let file = Path::new("/repo/src/a.ts");
    assert!(!filter.specifier_may_target_skipped("@app/core", file, false, None, &mut rule));
    assert!(filter.specifier_may_target_skipped("@app/dist/foo", file, false, None, &mut rule));

    for (pattern, target, spec) in [
        ("@dist/*", "dist/*", "@dist/chunk"),
        ("@p*", "src/*", "@pkg"),
        ("@x/*", "src/d*", "@x/ist/a"),
    ] {
        let cfg = tsconfig(pattern, target);
        let filter = super::super::SkippedPreFilter::new(root, dist_bit, &cfg, None, &session);
        let mut rule = None;
        assert!(filter.specifier_may_target_skipped(spec, file, false, None, &mut rule), "{spec}");
    }
}

#[test]
fn split_workspace_reports_withheld_runtime_beside_visible_types() {
    use crate::codebase::ts_resolver::TsConfigDiagnosticKind::BuildOutputImportsSkipped;
    let (_copy, parent) = repository("workspace-main-field");
    let root = parent.join("split");
    let (_, diagnostics) = run_with_diags(
        &mut context(&root).0,
        &args(&root, "load.ts"),
        Direction::Deps,
    );
    assert!(diagnostics.iter().any(|d| d.kind == BuildOutputImportsSkipped), "{diagnostics:?}");
}

#[test]
fn prepared_import_membership_rejects_misses_without_a_canonical_scan() {
    let root = crate::test_support::fixture_root("linked-scope");
    let file = root.join("direct.test.ts");
    let other = root.join("lib/value.ts");
    assert!(other.is_file());
    let files = super::GraphFiles::from_files(vec![file.clone()]);
    let session = AnalysisSession::disabled();
    let tiers = files.get_or_init_tiers(&session);
    tiers.reachable_visible(&session);
    assert_eq!(files.reachable_visible_path(&file), Some(file.as_path()));
    assert_eq!(files.reachable_visible_path(&other), None);
    assert!(tiers.ordinary.canonical_visible.cache.get().is_none());
    assert!(tiers.candidates.canonical_visible.cache.get().is_none());
}

#[path = "skipped_state_universe.rs"]
mod linked_admission;
