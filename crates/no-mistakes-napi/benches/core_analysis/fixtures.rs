use clap::Parser;
use no_mistakes::codebase::dependencies::{
    RelationshipArg, TraverseArgs, TraverseProjection, TsConfig,
};
use no_mistakes::codebase::ts_source::discover_visible_paths;
use no_mistakes::impacted_checks::ImpactedChecksArgs;
use std::path::{Path, PathBuf};

pub(super) const EXPECTED_CORE_ANALYSIS_CHECK_KEYS: usize = 8;
pub(super) const EXPECTED_GRAPH_GATES_CHECK_KEYS: usize = 7;
pub(super) const EXPECTED_SOURCE_FILES: usize = 14;
pub(super) const EXPECTED_IMPACTED_CHECKS: usize = 1;
// Ten distinct graph keys, including `src/lazy.ts`'s `import()`. Equivalent
// legacy-symbol lookups now reuse those session-scoped keys.
pub(super) const EXPECTED_MULTI_REPORT_RESOLVER_KEYS: u64 = 10;
pub(super) const EXPECTED_CHECK_RESOLVER_KEYS: u64 = 14;

pub(super) fn assert_check_keys(root: &Path, expected: usize) {
    let report =
        no_mistakes::benchmark_support::check_json(root).expect("check preflight should succeed");
    let value: serde_json::Value =
        serde_json::from_str(&report).expect("check report should be JSON");
    assert_eq!(
        value.as_object().map(|object| object.len()),
        Some(expected),
        "check top-level keys drifted for {}",
        root.display()
    );
}

pub(super) fn fixture_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/performance/core-analysis")
        .canonicalize()
        .expect("performance fixture should exist")
}

pub(super) fn tsconfig(root: &Path) -> TsConfig {
    TsConfig {
        dir: root.to_path_buf(),
        paths: vec![(
            "@core/*".to_string(),
            vec!["packages/core/src/*".to_string()],
        )],
        paths_dir: root.to_path_buf(),
        base_url: Some(root.to_path_buf()),
    }
}

pub(super) fn source_files(root: &Path) -> Vec<PathBuf> {
    let mut files = discover_visible_paths(root)
        .into_iter()
        .filter(|path| {
            matches!(
                path.extension().and_then(|extension| extension.to_str()),
                Some("ts" | "tsx" | "mts")
            )
        })
        .collect::<Vec<_>>();
    files.sort();
    assert_eq!(files.len(), EXPECTED_SOURCE_FILES);
    files
}

pub(super) fn traverse_args(
    root: &Path,
    roots: &[&str],
    relationship: RelationshipArg,
) -> TraverseArgs {
    traverse_args_relationships(root, roots, vec![relationship])
}

pub(super) fn traverse_args_relationships(
    root: &Path,
    roots: &[&str],
    relationships: Vec<RelationshipArg>,
) -> TraverseArgs {
    TraverseArgs {
        file_symbols: vec![None; roots.len()],
        file_entrypoints_are_structured: vec![false; roots.len()],
        root: Some(root.to_path_buf()),
        tsconfig: Some(root.join("tsconfig.json")),
        depth: None,
        filters: Vec::new(),
        target_modules: Vec::new(),
        tests: Vec::new(),
        format: None,
        json: true,
        relationships,
        include_symbols: false,
        candidate_include: Vec::new(),
        candidate_exclude: Vec::new(),
        projection: TraverseProjection::Graph,
        timings: false,
        files: roots.iter().map(PathBuf::from).collect(),
    }
}

#[derive(Parser)]
struct ImpactedBenchArgs {
    #[command(flatten)]
    args: ImpactedChecksArgs,
}

pub(super) fn impacted_args(root: &Path) -> ImpactedChecksArgs {
    ImpactedBenchArgs::try_parse_from([
        "impacted-bench",
        "--root",
        root.to_str().expect("fixture root should be UTF-8"),
        "--config",
        root.join(".no-mistakes.yml")
            .to_str()
            .expect("fixture config should be UTF-8"),
        "src/app.tsx",
    ])
    .expect("benchmark arguments should parse")
    .args
}
