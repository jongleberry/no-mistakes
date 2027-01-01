use super::*;
use no_mistakes_core::codebase::check_facts::{
    collect_check_facts_with_graph_files_playwright_sources_and_session, CheckFactPlan,
};

mod parse;

pub(super) fn native_fixture() -> PathBuf {
    no_mistakes_core::test_support::rule_fixture_root(RULE_ID)
        .parent()
        .unwrap()
        .join("native")
}

pub(super) fn native_config(name: &str) -> NoMistakesConfig {
    no_mistakes_core::config::v2::load_v2_config(
        &native_fixture(),
        Some(&native_fixture().join(name)),
    )
    .unwrap()
}

fn native_files() -> Vec<PathBuf> {
    [
        "src/Service.cs",
        "src/Suppressed.cs",
        "src/FileSuppressed.cs",
        "src/DynamicSuppress.cs",
        "src/Broken.cs",
        "Sources/App.swift",
        "Sources/Suppressed.swift",
        "Sources/FileSuppressed.swift",
        "Sources/Broken.swift",
        "outside/Excluded.cs",
        "outside/Excluded.swift",
    ]
    .iter()
    .map(|p| native_fixture().join(p))
    .collect()
}

#[test]
fn prepared_native_suppressions_are_borrowed_without_second_reads() {
    crate::tests::ensure_installed();
    let files = native_files();
    let config = native_config("default.yml");
    let sources = no_mistakes_core::codebase::rules::source_store_for_files(&files);
    let paths = required_files(&native_fixture(), &config, &files).unwrap();
    assert_eq!(paths.len(), 6, "{paths:?}");
    let observer = no_mistakes_core::diagnostics::InvocationObserver::new(true);
    let session = no_mistakes_core::codebase::analysis_session::AnalysisSession::new(Some(
        Arc::clone(&observer),
    ));
    let facts = {
        let _guard = no_mistakes_core::diagnostics::InvocationGuard::install(Arc::clone(&observer));
        collect_check_facts_with_graph_files_playwright_sources_and_session(
            &session,
            &native_fixture(),
            (paths.iter().cloned().collect(), Vec::new()),
            CheckFactPlan {
                csharp_attribute_paths: Arc::clone(&paths),
                lint_suppression_paths: Arc::clone(&paths),
                ..Default::default()
            },
            None,
            Arc::clone(&sources),
        )
    };
    let reads = sources.physical_read_count();
    let actual = check_prepared(
        &native_fixture(),
        &config,
        &files,
        &sources,
        Some(&facts),
        false,
    )
    .unwrap();
    assert!(!actual.is_empty());
    assert_eq!(sources.physical_read_count(), reads);
    assert_eq!(
        observer.snapshot().work.get("parse.files"),
        None,
        "C# and Swift files must not go through the OXC TS parser"
    );
}

#[test]
fn native_lexical_and_normalized_aliases_share_prepared_identity() {
    crate::tests::ensure_installed();
    let mut files = native_files();
    files.extend(
        files
            .clone()
            .iter()
            .map(|path| no_mistakes_core::codebase::ts_resolver::normalize_path(path)),
    );
    let actual =
        check_with_files(&native_fixture(), &native_config("default.yml"), &files).unwrap();
    assert!(actual.iter().any(|f| f.file == "src/Service.cs"));
    assert!(actual.iter().any(|f| f.file == "Sources/App.swift"));
    assert!(!actual.iter().any(|f| f.file.starts_with("outside/")));
}

#[test]
fn batch_check_fact_collection_handles_native_suppressions_without_oxc() {
    crate::tests::ensure_installed();
    use no_mistakes_core::codebase::check_facts::{
        collect_check_fact_batch_with_session, BatchCheckFactRequest, FamilyPathScope,
    };
    let root = native_fixture();
    let files = vec![root.join("src/Service.cs"), root.join("Sources/App.swift")];
    let config = native_config("default.yml");
    let sources = no_mistakes_core::codebase::rules::source_store_for_files(&files);
    let paths = required_files(&root, &config, &files).unwrap();
    let observer = no_mistakes_core::diagnostics::InvocationObserver::new(true);
    let session = no_mistakes_core::codebase::analysis_session::AnalysisSession::new(Some(
        Arc::clone(&observer),
    ));
    let maps = {
        let _guard = no_mistakes_core::diagnostics::InvocationGuard::install(Arc::clone(&observer));
        collect_check_fact_batch_with_session(
            &session,
            vec![BatchCheckFactRequest {
                root: root.clone(),
                files: files.clone(),
                graph_files: Vec::new(),
                plan: CheckFactPlan {
                    csharp_attribute_paths: Arc::clone(&paths),
                    lint_suppression_paths: Arc::clone(&paths),
                    ..Default::default()
                },
                integration_discovery: FamilyPathScope::All,
                playwright: None,
                sources: Arc::clone(&sources),
            }],
        )
    };
    assert_eq!(maps.len(), 1);
    let findings = check_prepared(&root, &config, &files, &sources, Some(&maps[0]), false).unwrap();
    assert!(findings.iter().any(|f| f.file == "src/Service.cs"));
    assert!(findings.iter().any(|f| f.file == "Sources/App.swift"));
    assert_eq!(observer.snapshot().work.get("parse.files"), None);
}

#[test]
fn batch_preserves_both_native_payloads_alongside_supplemental_typescript() {
    crate::tests::ensure_installed();
    use no_mistakes_core::codebase::check_facts::{
        collect_check_fact_batch_with_session, BatchCheckFactRequest, FamilyPathScope,
    };
    let root = native_fixture().canonicalize().unwrap();
    let native = root.join("src/Overlap.cs");
    let extra = no_mistakes_core::test_support::rule_fixture_root(RULE_ID)
        .join("src/quoted.ts")
        .canonicalize()
        .unwrap();
    let sources =
        no_mistakes_core::codebase::rules::source_store_for_files(&[native.clone(), extra.clone()]);
    let paths = Arc::new([native.clone()].into_iter().collect());
    let session = no_mistakes_core::codebase::analysis_session::AnalysisSession::disabled();
    let maps = collect_check_fact_batch_with_session(
        &session,
        vec![BatchCheckFactRequest {
            root,
            files: vec![native.clone()],
            graph_files: Vec::new(),
            plan: CheckFactPlan {
                production_import_paths: Arc::clone(&paths),
                csharp_attribute_paths: Arc::clone(&paths),
                lint_suppression_paths: paths,
                nested_control_paths: Arc::new([extra.clone()].into_iter().collect()),
                ..Default::default()
            },
            integration_discovery: FamilyPathScope::All,
            playwright: None,
            sources,
        }],
    );
    let facts = maps[0].ts.get(&native).unwrap();
    assert!(facts.production_imports.is_some());
    assert!(facts.lint_suppressions.is_some());
    assert!(maps[0].ts.contains_key(&extra));
}
