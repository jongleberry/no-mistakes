use super::*;
use no_mistakes_core::codebase::check_facts::CheckFileFacts;
use no_mistakes_core::codebase::dependencies::graph::from_raw_maps;
use no_mistakes_core::codebase::ts_resolver::{ScopedImportResolver, TsConfig, TsConfigCatalog};
use std::collections::HashMap;

mod helper_mocks;

fn fixture() -> PathBuf {
    no_mistakes_core::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/codebase-analysis/test-no-unmocked-dynamic-imports/fixture"),
    )
}

fn tsconfig(root: &Path) -> TsConfig {
    TsConfig {
        dir: root.to_path_buf(),
        paths: Vec::new(),
        paths_dir: root.to_path_buf(),
        base_url: None,
    }
}

fn dynamic_facts(path: &Path, source: &str) -> std::sync::Arc<CheckFileFacts> {
    let mut facts = CheckFileFacts::default();
    facts.source = Some(source.into());
    facts.dynamic_imports = Some(Box::new(super::super::ast::extract(path, source).unwrap()));
    facts.into()
}

fn fact_map(files: Vec<PathBuf>) -> CheckFactMap {
    let mut map = CheckFactMap::default();
    map.files = files;
    map
}

fn file_facts(source: Option<&str>, parse_error: Option<&str>) -> std::sync::Arc<CheckFileFacts> {
    let mut facts = CheckFileFacts::default();
    facts.source = source.map(Into::into);
    facts.parse_error = parse_error.map(ToOwned::to_owned);
    facts.into()
}

#[test]
fn per_test_requires_a_prepared_test_fact_entry() {
    let root = fixture();
    let test = root.join("tests/bad.test.mts");
    let visible: no_mistakes_core::fx::PathSet = [test.clone()].into_iter().collect();
    let config = NoMistakesConfig::default();
    let tsconfig = tsconfig(&root);
    let catalog = TsConfigCatalog::forced(&root, tsconfig, None);
    let resolver = ScopedImportResolver::new(&catalog, &visible);
    let graph = from_raw_maps(root.clone(), Default::default(), Default::default());
    let graph_files = GraphFiles::from_files_for_rules(vec![test.clone()]);
    let shared = fact_map(vec![test.clone()]);
    let dependency_cache = DashMap::new();

    let error = per_test::analyze(
        per_test::Request {
            bun: false,
            runtime: None,
            audit: &Default::default(),
            named_roots: &[],
            root: &root,
            config: &config,
            resolver: &resolver,
            graph: &graph,
            graph_files: &graph_files,
            visible_files: &visible,
            manual_mocks: &HashSet::new(),
            setup_mocks: &HashSet::new(),
            setup_files: &[],
            shared: &shared,
            dependency_cache: &dependency_cache,
            defer_suppression: false,
        },
        test,
    )
    .err()
    .expect("missing test facts must be reported");

    assert!(error.to_string().contains("missing shared facts"));
}

#[test]
fn per_test_analyzes_empty_prepared_dynamic_facts() {
    let root = fixture();
    let test = root.join("tests/bad.test.mts");
    let visible: no_mistakes_core::fx::PathSet = [test.clone()].into_iter().collect();
    let config = NoMistakesConfig::default();
    let tsconfig = tsconfig(&root);
    let catalog = TsConfigCatalog::forced(&root, tsconfig, None);
    let resolver = ScopedImportResolver::new(&catalog, &visible);
    let graph = from_raw_maps(root.clone(), Default::default(), Default::default());
    let graph_files = GraphFiles::from_files_for_rules(vec![test.clone()]);
    let mut shared = fact_map(vec![test.clone()]);
    shared.ts.insert(
        test.clone(),
        dynamic_facts(&test, "test('prepared facts', () => {});"),
    );
    let dependency_cache = DashMap::new();

    let result = per_test::analyze(
        per_test::Request {
            bun: false,
            runtime: None,
            audit: &Default::default(),
            named_roots: &[],
            root: &root,
            config: &config,
            resolver: &resolver,
            graph: &graph,
            graph_files: &graph_files,
            visible_files: &visible,
            manual_mocks: &HashSet::new(),
            setup_mocks: &HashSet::new(),
            setup_files: &[],
            shared: &shared,
            dependency_cache: &dependency_cache,
            defer_suppression: false,
        },
        test,
    )
    .unwrap();

    assert!(result.direct_findings.is_empty());
    assert!(result.reachable_findings.is_empty());
    assert!(result.reachable_suppression_file.is_none());
}

#[test]
fn prepared_reachability_skips_unavailable_facts_and_keeps_disabled_origin() {
    let root = fixture();
    let test = root.join("tests/disabled.test.mts");
    let dependency = root.join("src/unmocked-next-dynamic-component.mts");
    let visible: no_mistakes_core::fx::PathSet =
        [test.clone(), dependency.clone()].into_iter().collect();
    let config = NoMistakesConfig::default();
    let tsconfig = tsconfig(&root);
    let catalog = TsConfigCatalog::forced(&root, tsconfig, None);
    let resolver = ScopedImportResolver::new(&catalog, &visible);
    let mut forward = HashMap::new();
    forward.insert(test.clone(), vec![dependency.clone()]);
    let graph = from_raw_maps(root.clone(), forward, Default::default());
    let graph_files = GraphFiles::from_files_for_rules(vec![test.clone(), dependency.clone()]);
    let dependency_cache = DashMap::new();

    for facts in [
        None,
        Some(file_facts(None, Some("fixture parse error"))),
        Some(file_facts(Some("export const helper = true;"), None)),
    ] {
        let mut shared = fact_map(vec![test.clone(), dependency.clone()]);
        shared.ts.insert(
            test.clone(),
            dynamic_facts(
                &test,
                "// no-mistakes-disable-file test-no-unmocked-dynamic-imports\ntest('disabled', () => {});",
            ),
        );
        if let Some(facts) = facts {
            shared.ts.insert(dependency.clone(), facts);
        }

        let result = per_test::analyze(
            per_test::Request {
                bun: false,
                runtime: None,
                audit: &Default::default(),
                named_roots: &[],
                root: &root,
                config: &config,
                resolver: &resolver,
                graph: &graph,
                graph_files: &graph_files,
                visible_files: &visible,
                manual_mocks: &HashSet::new(),
                setup_mocks: &HashSet::new(),
                setup_files: &[],
                shared: &shared,
                dependency_cache: &dependency_cache,
                defer_suppression: true,
            },
            test.clone(),
        )
        .unwrap();

        assert!(result.reachable_findings.is_empty());
        assert_eq!(
            result.reachable_suppression_file.as_deref(),
            Some("tests/disabled.test.mts")
        );
    }
}
