use super::common::{
    discover_source_files, extract_file_with_factories, fixture, load_tsconfig,
    prepare_test_project,
};
use no_mistakes_rules_queues::graph_build::build_report;
use no_mistakes_rules_queues::{
    resolve_queue_relationships_with_resolver, EmptyTestScope, PathRemapper,
};
use no_mistakes_ts_analysis::ts_resolver::{normalize_path, ImportResolver, TsConfig};
use std::path::{Path, PathBuf};

fn resolve_import(
    specifier: &str,
    current_file: &Path,
    root: &Path,
    tsconfig: &TsConfig,
) -> Option<PathBuf> {
    ImportResolver::new(tsconfig)
        .with_queue_compatibility(root)
        .resolve(specifier, current_file)
}

#[test]
fn extract_file_records_import_forms_without_queue_semantics() {
    let root = fixture("syntax");
    let facts = extract_file_with_factories(&root.join("imports.ts"), &[]).unwrap();
    assert!(facts
        .imports
        .iter()
        .any(|import| import.imported == "default" && import.local == "Bull"));
    assert!(facts
        .imports
        .iter()
        .any(|import| import.imported == "legacyName" && import.local == "legacy"));
}

#[test]
fn resolver_handles_exact_paths_base_url_and_indexes() {
    let root = fixture("resolver");
    let tsconfig = load_tsconfig(&root, Some(&root.join("tsconfig.json"))).unwrap();
    let current = root.join("src/enqueue.ts");
    assert_eq!(
        resolve_import("@queues", &current, &root, &tsconfig),
        Some(root.join("src/queues/index.ts").canonicalize().unwrap())
    );
    assert_eq!(
        resolve_import("src/processors/worker", &current, &root, &tsconfig),
        Some(
            root.join("src/processors/worker.ts")
                .canonicalize()
                .unwrap()
        )
    );
    assert_eq!(
        resolve_import("@queue-dir", &current, &root, &tsconfig),
        Some(normalize_path(&root.join("src/queues/index.ts")))
    );
    assert_eq!(
        resolve_import("./direct.ts", &current, &root, &tsconfig),
        Some(root.join("src/direct.ts").canonicalize().unwrap())
    );
}

#[test]
fn resolver_accepts_jsonc_tsconfig() {
    let root = fixture("resolver");
    let tsconfig = load_tsconfig(&root, Some(&root.join("tsconfig-jsonc.json"))).unwrap();
    let current = root.join("src/enqueue.ts");
    assert_eq!(
        resolve_import("@queues", &current, &root, &tsconfig),
        Some(root.join("src/queues/index.ts").canonicalize().unwrap())
    );
}

#[test]
fn resolver_handles_relative_tsconfig_and_fallback_targets() {
    let root = fixture("resolver");
    let tsconfig = load_tsconfig(&root, Some(Path::new("tsconfig.json"))).unwrap();
    let current = root.join("src/enqueue.ts");
    assert_eq!(
        resolve_import("@fallback/worker", &current, &root, &tsconfig),
        Some(
            root.join("src/processors/worker.ts")
                .canonicalize()
                .unwrap()
        )
    );
}

#[test]
fn resolver_compatibility_preserves_configured_alias_order() {
    let root = fixture("resolver");
    let tsconfig = TsConfig {
        dir: root.clone(),
        paths_dir: root.clone(),
        base_url: None,
        paths: vec![
            ("@*".to_string(), vec!["src/*".to_string()]),
            (
                "@queues".to_string(),
                vec!["src/processors/worker".to_string()],
            ),
        ],
    };
    assert_eq!(
        resolve_import("@queues", &root.join("src/enqueue.ts"), &root, &tsconfig),
        Some(normalize_path(&root.join("src/queues/index.ts")))
    );
}

#[test]
fn resolver_defaults_when_no_tsconfig_exists() {
    let config = load_tsconfig(&fixture("basic"), None).unwrap();
    assert!(config.base_url.is_none());
    assert!(config.paths.is_empty());
}

#[test]
fn invalid_tsconfig_returns_parse_error() {
    let root = fixture("invalid-tsconfig");
    let err = load_tsconfig(&root, None).unwrap_err();
    assert!(!err.to_string().is_empty());
}

#[test]
fn discovery_skips_dependency_and_build_directories() {
    let root = fixture("syntax");
    let files = discover_source_files(&root);
    for skipped in ["node_modules", "target", "build"] {
        assert!(
            !files
                .iter()
                .any(|file| file.to_string_lossy().contains(skipped)),
            "discovered file under {skipped}"
        );
    }
}

#[test]
fn queue_compatibility_appends_extensions_to_dotted_import_stems() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/queue/dotted-worker");
    let config = load_tsconfig(&root, None).unwrap();
    let importer = root.join("src/enqueue.ts");
    assert_eq!(
        resolve_import("./worker.queue", &importer, &root, &config),
        Some(normalize_path(&root.join("src/worker.queue.ts"))),
    );
    assert_eq!(
        resolve_import("./worker.js", &importer, &root, &config),
        Some(normalize_path(&root.join("src/worker.ts"))),
    );
}

struct IdentityRemapper;

impl PathRemapper for IdentityRemapper {
    fn remap(&self, path: &Path) -> Option<PathBuf> {
        Some(normalize_path(path))
    }
}

#[test]
fn custom_remapper_out_of_facts_targets_do_not_panic() {
    for (fixture_name, dropped) in [("basic", "queues.ts"), ("factory-reexports", "hidden.mts")] {
        let mut prepared = prepare_test_project(&fixture(fixture_name), None, &[]).unwrap();
        let excluded = normalize_path(&prepared.root.join(dropped));
        assert!(prepared.facts.remove(&excluded).is_some(), "{fixture_name}");
        let resolver = prepared.resolver();
        let report = resolve_queue_relationships_with_resolver(
            &prepared.root,
            &prepared.facts,
            &resolver,
            &IdentityRemapper,
            &EmptyTestScope,
            |root, producers, workers, facts| {
                build_report(root, producers, workers, facts, &EmptyTestScope)
            },
        );
        assert!(
            !prepared.facts.contains_key(&excluded),
            "{fixture_name}: excluded path stayed removed ({} files left, {} producers)",
            prepared.facts.len(),
            report.producers.len(),
        );
    }
}
