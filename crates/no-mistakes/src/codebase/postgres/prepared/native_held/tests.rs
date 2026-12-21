use super::super::CheckFactPlan;
use std::path::PathBuf;

fn fixture(name: &str) -> (PathBuf, CheckFactPlan) {
    let root = crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/postgres-held-client-imported-calls/fixture")
            .join(name),
    );
    let source = std::fs::read_to_string(root.join(".no-mistakes.yml")).unwrap();
    let config = serde_yaml::from_str(&source).unwrap();
    let mut plan = CheckFactPlan::default();
    crate::codebase::postgres::configure_prepared_postgres_plan(&root, &config, &mut plan).unwrap();
    (root, plan)
}

#[test]
fn native_held_preserves_read_failure_after_inventory() {
    for (dir, file, label) in [
        ("native-go", "missing.go", "Go"),
        ("native-csharp", "Missing.cs", "C#"),
        ("native-swift", "Missing.swift", "Swift"),
        ("native-python", "missing.py", "Python"),
    ] {
        let (root, plan) = fixture(dir);
        let missing = root.join(file);
        let files = vec![missing.clone()];
        let sources = crate::codebase::rules::source_store_for_files(&files);
        let facts =
            crate::codebase::check_facts::collect_check_facts_with_graph_files_playwright_and_sources(
                &root,
                files,
                Vec::new(),
                plan,
                None,
                sources,
            );
        let expected = format!("Could not read {label} source");
        assert!(facts.postgres().native_held[&missing]
            .as_ref()
            .is_err_and(|error| error.contains(&expected)));
    }
}

#[test]
fn native_held_skips_unconfigured_files_without_reading() {
    let root = crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/postgres-held-client-imported-calls/fixture/native-go"),
    );
    let files = vec![root.join("orders.go")];
    let sources = crate::codebase::rules::source_store_for_files(&files);
    let facts =
        crate::codebase::check_facts::collect_check_facts_with_graph_files_playwright_and_sources(
            &root,
            files,
            Vec::new(),
            CheckFactPlan::default(),
            None,
            sources.clone(),
        );
    assert_eq!(sources.physical_read_count(), 0);
    assert!(facts.postgres().native_held.is_empty());
    assert_eq!(super::lang_for_extension("go"), Some(super::NativeLang::Go));
    assert_eq!(super::lang_for_extension("txt"), None);
    assert!(super::collect_source(super::NativeLang::Go, "package p\nfunc f() {}\n").is_ok());
}
