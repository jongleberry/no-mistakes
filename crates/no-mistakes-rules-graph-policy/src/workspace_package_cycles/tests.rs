use super::*;
use no_mistakes_core::config::v2::{
    schema::{RuleDef, RuleScope},
    NoMistakesConfig,
};
use std::path::Path;

// Output cases moved to the cli_pkgcfg_snapshot modules.

fn fixture_root(name: &str) -> PathBuf {
    no_mistakes_core::codebase::ts_resolver::normalize_path(
        &Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/workspace-package-cycles")
            .join(name),
    )
}

fn package_dependencies(path: &Path, dependency_types: &[&str]) -> BTreeSet<String> {
    no_mistakes_core::codebase::package_deps::dependency_names(path, dependency_types)
}

#[test]
fn dense_cycle_graph_reports_bounded_cycles_per_cyclic_edge() {
    let mut graph = BTreeMap::new();
    graph.insert(
        "a".to_string(),
        BTreeSet::from(["b".to_string(), "c".to_string()]),
    );
    graph.insert(
        "b".to_string(),
        BTreeSet::from(["a".to_string(), "c".to_string()]),
    );
    graph.insert(
        "c".to_string(),
        BTreeSet::from(["a".to_string(), "b".to_string()]),
    );

    let cycles = scc::cycle_keys(&graph);

    assert_eq!(
        cycles,
        BTreeSet::from([
            "a -> b".to_string(),
            "a -> c".to_string(),
            "b -> c".to_string(),
        ])
    );
}

#[test]
fn overlapping_component_reports_cycles_beyond_an_allowlisted_pair() {
    let mut graph = BTreeMap::new();
    graph.insert("a".to_string(), BTreeSet::from(["b".to_string()]));
    graph.insert(
        "b".to_string(),
        BTreeSet::from(["a".to_string(), "c".to_string()]),
    );
    graph.insert("c".to_string(), BTreeSet::from(["b".to_string()]));

    let mut cycles = scc::cycle_keys(&graph);
    cycles.remove("a -> b");

    assert_eq!(cycles, BTreeSet::from(["b -> c".to_string()]));
}

#[test]
fn cycle_detection_ignores_external_edges_inside_cyclic_components() {
    let mut graph = BTreeMap::new();
    graph.insert(
        "a".to_string(),
        BTreeSet::from(["b".to_string(), "outside".to_string()]),
    );
    graph.insert("b".to_string(), BTreeSet::from(["a".to_string()]));
    graph.insert("outside".to_string(), BTreeSet::new());

    assert_eq!(
        scc::cycle_keys(&graph),
        BTreeSet::from(["a -> b".to_string()])
    );
}

#[test]
fn cycle_detection_handles_self_cycles_and_external_edges() {
    let mut graph = BTreeMap::new();
    graph.insert(
        "a".to_string(),
        BTreeSet::from(["a".to_string(), "outside".to_string()]),
    );
    graph.insert("b".to_string(), BTreeSet::from(["outside".to_string()]));

    assert_eq!(scc::cycle_keys(&graph), BTreeSet::from(["a".to_string()]));
}

#[test]
fn cycle_detection_returns_empty_for_acyclic_graph() {
    let mut graph = BTreeMap::new();
    graph.insert("a".to_string(), BTreeSet::from(["b".to_string()]));
    graph.insert("b".to_string(), BTreeSet::new());

    assert!(scc::cycle_keys(&graph).is_empty());
}

#[test]
fn package_dependency_helpers_tolerate_missing_and_invalid_files() {
    let root = fixture_root("invalid-package-json");

    assert!(package_dependencies(&root.join("missing/package.json"), &["dependencies"]).is_empty());
    assert!(
        package_dependencies(&root.join("packages/api/package.json"), &["dependencies"]).is_empty()
    );
    assert_eq!(scc::canonical_cycle(""), "");
}

#[test]
fn empty_workspace_and_wrapped_cycle_helpers() {
    let root = fixture_root("invalid-package-json");
    let files = vec![root.join("packages/api/package.json")];

    assert_eq!(scc::canonical_cycle("b -> a -> b"), "a -> b");
    assert_eq!(scc::canonical_cycle("a -> "), "");

    let mut invalid = NoMistakesConfig::default();
    invalid.rules.push(RuleDef {
        rule: RULE_ID.to_string(),
        scope: Some(RuleScope::Repository),
        options: serde_yaml::from_str("true").unwrap(),
        ..Default::default()
    });
    assert!(check_with_files(&root, &invalid, &files).is_err());
}

#[test]
fn non_string_versions_are_not_workspace_edges() {
    let root = fixture_root("non-string-version");
    let files = [
        root.join("package.json"),
        root.join("packages/a/package.json"),
        root.join("packages/b/package.json"),
    ];
    let sources = no_mistakes_core::codebase::rules::source_store_for_files(&files);
    assert!(super::edges::package_version(&root.join("packages/missing"), &sources).is_none());
}

#[test]
fn local_paths_count_only_when_they_are_the_package_directory() {
    let root = fixture_root("file-cycle");
    let package_a = root.join("packages/a");
    let package_b = root.join("packages/b");
    let absolute = package_b.to_str().expect("fixture path is unicode");
    assert!(super::edges::path_is_package_dir(
        absolute, &package_a, &package_b
    ));
    assert!(!super::edges::path_is_package_dir(
        "", &package_a, &package_b
    ));
    assert!(!super::edges::path_is_package_dir(
        package_a.to_str().expect("fixture path is unicode"),
        &package_a,
        &package_b
    ));
    let manifest = package_b.join("package.json");
    assert!(super::edges::path_is_package_dir(
        manifest.to_str().expect("fixture path is unicode"),
        &package_a,
        &package_b
    ));
}

#[test]
fn stale_allowances_require_checked_files_and_raw_findings() {
    let root = no_mistakes_core::codebase::ts_resolver::normalize_path(
        &std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/rules/unused-allow-other"),
    );
    let config: no_mistakes_core::config::v2::NoMistakesConfig =
        serde_yaml::from_str(&std::fs::read_to_string(root.join(".no-mistakes.yml")).unwrap())
            .unwrap();
    let files = no_mistakes_core::codebase::ts_source::discover_files(
        &root,
        &config.filesystem.skip_directories,
    );
    let findings = super::check_with_files(&root, &config, &files).unwrap();
    assert_eq!(findings.len(), 1, "{findings:?}");
    assert_eq!(findings[0].rule, "unused-allow-entry");
    let findings = super::check_with_files(&root, &config, &[]).unwrap();
    assert!(findings.is_empty(), "{findings:?}");
}

#[test]
fn cycle_and_allow_audits_construct_one_workspace() {
    let saved =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/rules/unused-allow-other");
    for allow in [false, true] {
        let fixture = no_mistakes_core::test_support::materialize_saved_fixture(&saved);
        let root = fixture.path();
        let mut config: no_mistakes_core::config::v2::NoMistakesConfig =
            serde_yaml::from_str(&std::fs::read_to_string(root.join(".no-mistakes.yml")).unwrap())
                .unwrap();
        config.rules.retain(|rule| rule.rule == RULE_ID);
        if !allow {
            config.rules[0]
                .options
                .set("allowlist", Vec::<String>::new())
                .unwrap();
        }
        let files = no_mistakes_core::codebase::ts_source::discover_files(root, &[]);
        let sources = no_mistakes_core::codebase::rules::source_store_for_files(&files);
        let (findings, loads) = workspaces::load_metrics_tests::count(root, || {
            super::check_with_files_and_sources(root, &config, &files, &sources).unwrap()
        });
        assert_eq!(loads, 1);
        assert_eq!(findings.len(), usize::from(allow));
    }
}
