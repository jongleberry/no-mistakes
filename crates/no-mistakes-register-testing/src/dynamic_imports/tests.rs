use super::with_facts::{check_standalone as check, check_with_facts, check_with_prepared_facts};
use super::*;
use anyhow::Result;
use dashmap::DashMap;
use no_mistakes_core::codebase::dependencies::graph::from_raw_maps;
use no_mistakes_core::codebase::dependencies::graph::{DepGraph, GraphBuildPlan};
use no_mistakes_core::codebase::ts_resolver::{load_tsconfig, ImportResolver, TsConfig};
use no_mistakes_core::codebase::ts_source::has_disable_comment;
use no_mistakes_core::config::v2::NoMistakesConfig;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

mod callback_aliases;
mod callback_setups;
mod callback_syntax;
mod conditional_requires;
mod eager_switch_bigint;
mod effort_suppression;
mod imported_helpers;
mod legacy_errors;
mod mock_cut;
mod mock_specifiers;
mod project_setups;
mod recovered_matchers;
mod request_sources;
mod runner_compatibility;
mod visibility;
mod workspaces;

pub(super) fn fixture() -> PathBuf {
    no_mistakes_core::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/codebase-analysis/test-no-unmocked-dynamic-imports/fixture"),
    )
}

pub(super) fn run_prepared_graph_check(
    root: &Path,
    config_path: Option<&Path>,
    tsconfig_path: Option<&Path>,
    shared: &no_mistakes_core::codebase::check_facts::CheckFactMap,
) -> Result<Vec<RuleFinding>> {
    let config = no_mistakes_core::config::v2::load_v2_config(root, config_path)?;
    let visible = shared.files();
    let sources = no_mistakes_core::codebase::rules::source_store_for_files(visible);
    let prepared_tsconfig =
        no_mistakes_core::codebase::ts_resolver::resolve_tsconfig_from_visible_and_sources(
            tsconfig_path,
            root,
            visible,
            &sources,
        )?;
    let session = Arc::new(
        no_mistakes_core::codebase::analysis_session::AnalysisSession::new(
            no_mistakes_core::diagnostics::current(),
        ),
    );
    let catalog = Arc::new(
        no_mistakes_core::codebase::rules::run::prepared_tsconfig_catalog(
            root,
            tsconfig_path,
            &prepared_tsconfig,
            visible,
            &sources,
            Some(&config),
        ),
    );
    let supplemented =
        no_mistakes_core::codebase::rules::test_no_unmocked_dynamic_imports::supplement_runner_facts(
            root, &config, &catalog, shared, &session, &sources,
        );
    let shared = supplemented.as_ref().unwrap_or(shared);
    let graph = DepGraph::build_with_complete_check_facts_and_session(
        no_mistakes_core::codebase::dependencies::graph::CompleteCheckFactGraphBuildRequest {
            root,
            tsconfig: &prepared_tsconfig,
            tsconfig_catalog: &catalog,
            plan: GraphBuildPlan::imports_and_workspace(),
            files: shared.graph_file_universe().to_vec(),
            config_path,
            facts: shared,
        },
        Arc::clone(&session),
    )?;
    let prepared = (super::RULE.check_prepared_graph)(
        no_mistakes_core::codebase::rules::test_no_unmocked_dynamic_imports::PreparedFactsGraphRequest {
            root,
            config: &config,
            tsconfig_catalog: &catalog,
            shared,
            graph: &graph,
            session: &session,
            sources: &sources,
            defer_suppression: false,
        },
    )?;
    Ok(prepared.findings)
}

fn resolve_tsconfig(root: &Path, explicit: Option<&Path>) -> Result<TsConfig> {
    no_mistakes_core::codebase::ts_resolver::resolve_tsconfig(explicit, root)
}

fn collect_reachable_findings(
    ctx: reachable::ReachableContext<'_>,
    test_file: &Path,
    mocks: &HashSet<PathBuf>,
    dependency_cache: &DashMap<PathBuf, Arc<Vec<PathBuf>>>,
) -> Vec<RuleFinding> {
    reachable::test_api::collect(ctx, test_file, mocks, dependency_cache)
        .unwrap()
        .findings
        .into_iter()
        .map(|entry| entry.finding)
        .collect()
}

#[test]
fn typed_mock_carrier_does_not_leak_mocked_leaf_into_reachability_scanning() {
    // Regression for #506: `vi.mock(import("./dep"), factory)`'s carrier is a real
    // ImportExpression AST node, so the shared dependency graph (built independently of
    // this rule's own extractor) records a dynamic-import edge from the test file to the
    // mocked leaf even when the test never dynamically imports it directly. Before the
    // `reachable::collect` fix, this made the mocked leaf's own (unmocked) internal
    // dynamic import look reachable and reportable, even though the leaf never executes
    // once mocked. Covers both the typed and string-literal mock forms.
    let root = fixture();
    let config = no_mistakes_core::config::v2::load_v2_config(&root, None).unwrap();
    let findings = check(&root, &config, None).unwrap();
    assert!(
        !findings.iter().any(|f| {
            f.file.contains("typed-mock-reachable")
                || f.file.contains("string-mock-reachable")
                || f.target.as_deref() == Some("src/typed-mock-reachable-internal.mts")
                || f.target.as_deref() == Some("src/typed-mock-reachable-leaf.mts")
        }),
        "a mocked leaf's own internals must not be scanned via reachability: {findings:?}"
    );
}

#[test]
fn fixture_reports_unmocked_transitive_and_nonliteral_dynamic_imports() {
    let root = fixture();
    let config = no_mistakes_core::config::v2::load_v2_config(&root, None).unwrap();
    let findings = check(&root, &config, None).unwrap();
    assert!(findings
        .iter()
        .any(|f| f.target.as_deref() == Some("src/unmocked-child.mts")));
    assert!(findings
        .iter()
        .any(|f| f.message.contains("dynamic import")));
    assert!(!findings
        .iter()
        .any(|f| f.file.contains("disabled.test.mts")));
    assert!(!findings
        .iter()
        .any(|f| f.target.as_deref() == Some("src/types.mts")));
    assert!(findings.iter().any(|f| {
        f.file == "tests/jest-setup-leak.test.mts"
            && f.target.as_deref() == Some("src/jest-setup-target.mts")
    }));
    // A separate test mocks this target, but that cannot cover this test's
    // unmocked path to the same source import.
    assert!(findings.iter().any(|f| {
        f.file == "src/next-dynamic-component.mts"
            && f.target.as_deref() == Some("src/dynamic-leaf.mts")
    }));
    assert!(!findings.iter().any(|f| {
        f.file == "src/next-dynamic-colocated.tsx"
            && f.target.as_deref() == Some("src/topic-edit-tabs.tsx")
    }));
    assert!(findings.iter().any(|f| {
        f.file == "src/unmocked-next-dynamic-component.mts"
            && f.target.as_deref() == Some("src/dynamic-leaf.mts")
    }));
}

#[test]
fn typed_mock_import_specifiers_cover_dependencies_and_keep_factory_imports() {
    // Regression for issue #506: `vi.mock(import("./dep"), factory)` /
    // `vi.doMock(import("./dep"), factory)` must cover the typed dependency, and a genuine
    // dynamic import written inside the factory body must still be flagged.
    let root = fixture();
    let config = no_mistakes_core::config::v2::load_v2_config(&root, None).unwrap();
    let findings = check(&root, &config, None).unwrap();
    assert!(
        !findings
            .iter()
            .any(|f| f.file == "tests/typed-mock.test.mts"),
        "typed vi.mock specifier must cover the dependency"
    );
    assert!(
        !findings
            .iter()
            .any(|f| f.file == "tests/typed-do-mock.test.mts"),
        "typed vi.doMock specifier must cover the dependency"
    );
    assert!(
        !findings
            .iter()
            .any(|f| f.target.as_deref() == Some("src/typed-covered.mts")),
        "the type-carrier import must never itself be flagged"
    );
    assert!(
        findings.iter().any(|f| {
            f.file == "tests/typed-mock-factory.test.mts"
                && f.target.as_deref() == Some("src/typed-factory-leaf.mts")
        }),
        "a genuine dynamic import inside the mock factory body must still be flagged"
    );
}

#[test]
fn next_line_disable_suppresses_import() {
    let root = fixture();
    let config = no_mistakes_core::config::v2::load_v2_config(&root, None).unwrap();
    let disabled = root.join("tests").join("next-line-disabled.test.mts");
    let source = std::fs::read_to_string(&disabled).unwrap();
    assert!(has_disable_comment(&source, 5, RULE_ID));

    assert!(check(&root, &config, None)
        .unwrap()
        .iter()
        .all(|f| !f.file.contains("next-line-disabled")));
}

#[test]
fn reachable_dependencies_respect_skips_and_disable_comments() {
    let root = fixture();
    let tsconfig = load_tsconfig(&root.join("tsconfig.json")).unwrap();
    let resolver = ImportResolver::new(&tsconfig);
    let mocks = HashSet::new();

    for (case, dependency, skip_directories) in [
        (
            "reachable-disabled-file",
            "src/reachable-disabled-file.mts",
            Vec::new(),
        ),
        (
            "reachable-disabled-line",
            "src/reachable-disabled-line.mts",
            Vec::new(),
        ),
        (
            "reachable-skipped-prefix",
            "src/generated/reachable-skipped.mts",
            vec!["src/generated".to_string()],
        ),
    ] {
        let test_file = root.join("cases").join(format!("{case}.case.mts"));
        let dependency = root.join(dependency);
        let mut forward = HashMap::new();
        forward.insert(test_file.clone(), vec![dependency]);
        let graph = from_raw_maps(root.clone(), forward, Default::default());
        let mut config = NoMistakesConfig::default();
        config.filesystem.skip_directories = skip_directories;
        let dependency_cache = DashMap::new();
        let findings = collect_reachable_findings(
            reachable::ReachableContext {
                runtime: None,
                named_roots: &[],
                root: &root,
                config: &config,
                resolver: &resolver,
                graph: &graph,
                graph_files: None,
                file_universe: None,
                shared: None,
                file_cache: None,
            },
            &test_file,
            &mocks,
            &dependency_cache,
        );

        assert!(findings.is_empty(), "{case} should not report findings");
    }
}

#[test]
fn reachable_check_shared_skips_dep_with_disable_file_comment() {
    let root = fixture();
    let tsconfig = TsConfig {
        dir: root.clone(),
        paths: vec![],
        paths_dir: root.clone(),
        base_url: None,
    };
    let resolver = ImportResolver::new(&tsconfig);
    let test_file = root.join("cases").join("reachable-disabled-file.case.mts");
    let dep = root.join("src").join("reachable-disabled-file.mts");
    let mut forward = HashMap::new();
    forward.insert(test_file.clone(), vec![dep.clone()]);
    let graph = from_raw_maps(root.clone(), forward, Default::default());
    let dep_source = std::fs::read_to_string(&dep).unwrap();
    let dep_facts = ast::extract(&dep, &dep_source).unwrap();
    let mut shared_ts = HashMap::new();
    shared_ts.insert(dep.clone(), {
        let mut facts = no_mistakes_core::codebase::check_facts::CheckFileFacts::default();
        facts.source = Some(dep_source.into());
        facts.dynamic_imports = Some(dep_facts);
        facts.into()
    });
    let mut shared = no_mistakes_core::codebase::check_facts::CheckFactMap::default();
    shared.files = vec![dep];
    shared.ts = shared_ts.into();
    let mocks = HashSet::new();
    let dependency_cache = DashMap::new();
    let config = no_mistakes_core::config::v2::NoMistakesConfig::default();
    let findings = collect_reachable_findings(
        reachable::ReachableContext {
            runtime: None,
            named_roots: &[],
            root: &root,
            config: &config,
            resolver: &resolver,
            graph: &graph,
            graph_files: None,
            file_universe: None,
            shared: Some(&shared),
            file_cache: None,
        },
        &test_file,
        &mocks,
        &dependency_cache,
    );
    assert!(findings.is_empty());
}

#[test]
fn reachable_check_uses_shared_facts_without_disk_read() {
    // Performance regression test: when shared facts are available for a dep,
    // reachable source analysis must use them instead of reading from disk.
    // A nonexistent dep path proves no disk access occurred.
    let root = fixture();
    let tsconfig = TsConfig {
        dir: root.clone(),
        paths: vec![],
        paths_dir: root.clone(),
        base_url: None,
    };
    let resolver = ImportResolver::new(&tsconfig);
    let test_file = root.join("tests").join("bad.test.mts");
    let fake_dep = root.join("src").join("nonexistent-dep.mts");
    let mut forward = HashMap::new();
    forward.insert(test_file.clone(), vec![fake_dep.clone()]);
    let graph = from_raw_maps(root.clone(), forward, Default::default());
    let mut shared_ts = HashMap::new();
    shared_ts.insert(fake_dep.clone(), {
        let mut facts = no_mistakes_core::codebase::check_facts::CheckFileFacts::default();
        facts.source = Some("export const x = 1".into());
        facts.dynamic_imports = Some(ast::TestFacts::default());
        facts.into()
    });
    let mut shared = no_mistakes_core::codebase::check_facts::CheckFactMap::default();
    shared.files = vec![fake_dep.clone()];
    shared.ts = shared_ts.into();
    let mocks = HashSet::new();
    let dependency_cache = DashMap::new();
    let config = no_mistakes_core::config::v2::NoMistakesConfig::default();
    collect_reachable_findings(
        reachable::ReachableContext {
            runtime: None,
            named_roots: &[],
            root: &root,
            config: &config,
            resolver: &resolver,
            graph: &graph,
            graph_files: None,
            file_universe: None,
            shared: Some(&shared),
            file_cache: None,
        },
        &test_file,
        &mocks,
        &dependency_cache,
    );
    // dep was not on disk — success proves shared facts were used, not disk
    assert!(!fake_dep.exists());
}

#[test]
fn reachable_check_does_not_fall_back_to_disk_when_shared_facts_incomplete() {
    // A prepared entry is authoritative even when its source or extracted
    // dynamic-import facts are incomplete; only shared=None uses legacy disk
    // parsing. This protects one-pass request ownership.
    let root = fixture();
    let tsconfig = TsConfig {
        dir: root.clone(),
        paths: vec![],
        paths_dir: root.clone(),
        base_url: None,
    };
    let resolver = ImportResolver::new(&tsconfig);
    let test_file = root.join("tests").join("good.test.mts");
    let dep = root.join("src").join("unmocked-next-dynamic-component.mts");
    let mut forward = HashMap::new();
    forward.insert(test_file.clone(), vec![dep.clone()]);
    let graph = from_raw_maps(root.clone(), forward, Default::default());
    let mut shared_ts = HashMap::new();
    // dep is in shared.ts but with source=None (incomplete facts). The file
    // also exists in the fixture and has an unmocked import, so a disk
    // fallback would produce a finding.
    shared_ts.insert(dep.clone(), {
        let mut facts = no_mistakes_core::codebase::check_facts::CheckFileFacts::default();
        facts.source = None;
        facts.dynamic_imports = None;
        facts.into()
    });
    let mut shared = no_mistakes_core::codebase::check_facts::CheckFactMap::default();
    shared.files = vec![dep];
    shared.ts = shared_ts.into();
    let mocks = HashSet::new();
    let dependency_cache = DashMap::new();
    let config = no_mistakes_core::config::v2::NoMistakesConfig::default();
    let findings = collect_reachable_findings(
        reachable::ReachableContext {
            runtime: None,
            named_roots: &[],
            root: &root,
            config: &config,
            resolver: &resolver,
            graph: &graph,
            graph_files: None,
            file_universe: None,
            shared: Some(&shared),
            file_cache: None,
        },
        &test_file,
        &mocks,
        &dependency_cache,
    );
    assert!(findings.is_empty());
}

#[test]
fn resolve_tsconfig_covers_explicit_and_default_paths() {
    let root = fixture();
    assert!(resolve_tsconfig(&root, Some(&root.join("tsconfig.json")))
        .unwrap()
        .base_url
        .is_some());
    let temp = tempfile::tempdir().unwrap();
    assert!(resolve_tsconfig(temp.path(), None)
        .unwrap()
        .base_url
        .is_none());
}

/// `ignore` drops the finding on a config. It must not hide an import that `report` shows.
#[test]
fn ignore_gives_every_import_finding_that_report_gives() {
    use no_mistakes_core::config::v2::Unanalyzable;
    use std::collections::BTreeSet;

    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/test-no-unmocked-dynamic-imports/fixture/jest-setup-forms");
    let root = no_mistakes_core::codebase::ts_resolver::normalize_path(&root);
    let mut configs = 0;
    for path in no_mistakes_core::codebase::ts_source::discover_visible_paths(&root) {
        if path.parent() != Some(root.as_path())
            || path.extension().is_none_or(|extension| extension != "yml")
        {
            continue;
        }
        let imports = |policy| {
            let mut config =
                no_mistakes_core::config::v2::load_v2_config(&root, Some(&path)).unwrap();
            config.unanalyzable = Some(policy);
            check(&root, &config, None)
                .unwrap()
                .into_iter()
                .filter(|finding| finding.file.ends_with(".ts"))
                .map(|finding| (finding.file, finding.line))
                .collect::<BTreeSet<_>>()
        };
        let ignored = imports(Unanalyzable::Ignore);
        assert!(
            ignored.is_superset(&imports(Unanalyzable::Report)),
            "{path:?}"
        );
        assert!(!ignored.is_empty(), "{path:?}");
        configs += 1;
    }
    assert!(configs > 25, "{configs} configs");
}
