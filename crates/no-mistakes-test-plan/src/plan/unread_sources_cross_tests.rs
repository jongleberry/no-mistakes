use super::{compile_globs, is_framework_file, path_source_language};
use no_mistakes_core::codebase::lang_frontends::source_text::SourceLanguage;
use no_mistakes_core::tests::TestFramework;
use std::path::Path;

#[test]
fn path_source_language_maps_supported_extensions_and_manifests() {
    for (file, expected) in [
        ("app/jobs.py", Some(SourceLanguage::Python)),
        ("go/main.go", Some(SourceLanguage::Go)),
        ("go/go.mod", Some(SourceLanguage::Go)),
        ("rust/lib.rs", Some(SourceLanguage::Rust)),
        ("rust/Cargo.toml", Some(SourceLanguage::Rust)),
        ("ruby/model.rb", Some(SourceLanguage::Ruby)),
        ("php/index.php", Some(SourceLanguage::Php)),
        ("php/composer.json", Some(SourceLanguage::Php)),
        ("java/Main.java", Some(SourceLanguage::Java)),
        ("kotlin/Main.kt", Some(SourceLanguage::Kotlin)),
        ("kotlin/build.gradle.kts", Some(SourceLanguage::Kotlin)),
        ("elixir/app.ex", Some(SourceLanguage::Elixir)),
        ("elixir/app_test.exs", Some(SourceLanguage::Elixir)),
        ("dart/main.dart", Some(SourceLanguage::Dart)),
        ("dart/pubspec.yaml", Some(SourceLanguage::Dart)),
        ("web/app.ts", None),
    ] {
        assert_eq!(path_source_language(Path::new(file)), expected, "{file}");
    }
}

#[test]
fn is_framework_file_matches_expected_extensions() {
    assert!(is_framework_file(
        TestFramework::Vitest,
        Path::new("web/app.ts")
    ));
    assert!(!is_framework_file(
        TestFramework::Vitest,
        Path::new("go/main.go")
    ));
    assert!(is_framework_file(
        TestFramework::Swift,
        Path::new("swift/Client.swift")
    ));
    assert!(!is_framework_file(
        TestFramework::Swift,
        Path::new("web/app.ts")
    ));
    assert!(is_framework_file(
        TestFramework::Dotnet,
        Path::new("dotnet/Client.cs")
    ));
    assert!(!is_framework_file(
        TestFramework::Dotnet,
        Path::new("web/app.ts")
    ));
}

#[test]
fn compile_globs_handles_empty_and_valid_patterns() {
    assert!(compile_globs(&[]).is_none());
    let set = compile_globs(&["web/queues/**".to_owned()]).expect("valid globset");
    assert!(set.is_match("web/queues/producer.ts"));
    assert!(!set.is_match("python/worker.py"));
}

#[test]
fn warnings_filters_non_language_frameworks_and_keeps_all_for_none() {
    use no_mistakes_core::codebase::lang_frontends::source_text::read_or_record;
    use no_mistakes_core::codebase::ts_source::{FileInventory, SourceStore};
    use std::path::PathBuf;
    use std::sync::Arc;

    let root = PathBuf::from("/nonexistent-unread-sources-root");
    let go_file = root.join("go/routes/latin1.go");
    let sources = SourceStore::new(Arc::new(FileInventory::from_paths(std::slice::from_ref(
        &go_file,
    ))));
    assert!(read_or_record(&go_file, SourceLanguage::Go, &sources).is_none());

    assert!(super::super::warnings(&root, Some(TestFramework::Vitest), &sources, &[]).is_empty());
    let all = super::super::warnings(&root, None, &sources, &[]);
    assert_eq!(all.len(), 1);
    assert_eq!(all[0].file, "go/routes/latin1.go");
    let go = super::super::warnings(&root, Some(TestFramework::Go), &sources, &[]);
    assert_eq!(go.len(), 1);
    assert_eq!(go[0].file, "go/routes/latin1.go");
}

#[test]
fn vitest_entrypoint_plan_warns_on_reachable_unread_backend_sources() {
    let root = no_mistakes_core::codebase::ts_resolver::normalize_path(
        &std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/codebase-analysis/plan-unread-backend/fixture"),
    );
    let mut args = no_mistakes_core::tests::PlanArgs {
        framework: Some(TestFramework::Vitest),
        root,
        config: None,
        tsconfig: None,
        base: None,
        head: None,
        from_git_diff: None,
        changed_file: Vec::new(),
        changed_files: None,
        changes: None,
        diff: None,
        diff_stdin: false,
        diff_command: None,
        entrypoints: Vec::new(),
        entrypoint_symbols: Vec::new(),
        include_symbols: false,
        diff_content: None,
        environment: "pre-push".into(),
        limit_percent: None,
        limit_files: None,
        global_config_fallback: None,
        unresolved_config: None,
        direct_test_owner: false,
        format: None,
        json: false,
        full_warning_files: false,
        include_comment: false,
        include_glob: Vec::new(),
        configuration: None,
    };
    for entry in ["go/money/money.go", "go/money/money.go#Format"] {
        args.entrypoints = vec![entry.into()];
        let plan = crate::plan::detailed_plan(&args).unwrap();
        let mut unread: Vec<&str> = plan
            .warnings
            .iter()
            .filter(|w| w.r#type == "unreadable-source")
            .map(|w| w.file.as_str())
            .collect();
        unread.sort_unstable();
        assert_eq!(
            unread,
            ["go/routes/latin1.go", "python/workers/latin1_worker.py"]
        );
    }
}
