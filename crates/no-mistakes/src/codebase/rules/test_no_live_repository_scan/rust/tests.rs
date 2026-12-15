use super::super::config::{AnalyzerCommand, Enumerator, Language, Options, RuntimeAsset};
use super::super::{check_rust, check_rust_findings, has_rust_application, has_typescript_application};
use crate::codebase::rules::filesystem_dispatch::run_filesystem_rules_with_config_and_snapshot;
use crate::codebase::ts_source::{discover_with_extensions, VisiblePathSnapshot};
use crate::config::v2::load_v2_config;
use std::path::PathBuf;

fn rust_fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/test-no-live-repository-scan/rust")
        .join(name)
}

#[test]
fn validates_language_specific_options() {
    let ts_with_entry = Options {
        entrypoints: vec!["check".into()],
        ..Options::default()
    };
    assert!(ts_with_entry.validate().is_err());

    let ts_with_baseline = Options {
        baseline_file: Some("base.json".into()),
        ..Options::default()
    };
    assert!(ts_with_baseline.validate().is_err());

    let rust_with_roots = Options {
        language: Language::Rust,
        roots: Some(serde_yaml::Value::Null),
        ..Options::default()
    };
    assert!(rust_with_roots.validate().is_err());

    let rust_with_enum = Options {
        language: Language::Rust,
        enumerators: vec![Enumerator {
            module: "fs".into(),
            export: None,
        }],
        ..Options::default()
    };
    assert!(rust_with_enum.validate().is_err());

    let rust_with_asset = Options {
        language: Language::Rust,
        runtime_assets: vec![RuntimeAsset {
            root: "assets".into(),
            reason: "shipped".into(),
        }],
        ..Options::default()
    };
    assert!(rust_with_asset.validate().is_err());

    let rust_bad_entry = Options {
        language: Language::Rust,
        entrypoints: vec!["bad path".into()],
        ..Options::default()
    };
    assert!(rust_bad_entry.validate().is_err());

    let rust_blank_baseline = Options {
        language: Language::Rust,
        baseline_file: Some("   ".into()),
        ..Options::default()
    };
    assert!(rust_blank_baseline.validate().is_err());

    let valid = Options {
        language: Language::Rust,
        entrypoints: vec!["generate_impacted_checks".into(), "PreparedGenericChecks::new".into()],
        analyzers: vec![AnalyzerCommand {
            command: "no-mistakes".into(),
            args: vec!["check".into()],
        }],
        baseline_file: Some(".baseline.json".into()),
        ..Options::default()
    };
    assert!(valid.validate().is_ok());
}

#[test]
fn rust_pass_fixture_has_no_findings() {
    let root = rust_fixture("pass");
    let config = load_v2_config(&root, None).unwrap();
    assert!(has_rust_application(&config));
    assert!(!has_typescript_application(&config));
    let snapshot = VisiblePathSnapshot::new(&root);
    let files = discover_with_extensions(&root, &config.filesystem.skip_directories, &["rs"]);
    let sources = snapshot.source_store_for(&root);
    let out = check_rust(&root, &config, &files, &sources, false).unwrap();
    assert!(out.findings.is_empty(), "{:?}", out.findings);
    assert!(out.advisories.is_empty(), "{:?}", out.advisories);
}

#[test]
fn rust_fail_fixture_reports_live_scans_and_respects_suppression() {
    let root = rust_fixture("fail");
    let config = load_v2_config(&root, None).unwrap();
    let snapshot = VisiblePathSnapshot::new(&root);
    let files = discover_with_extensions(&root, &config.filesystem.skip_directories, &["rs"]);
    let sources = snapshot.source_store_for(&root);

    let unsuppressed = check_rust_findings(&root, &config, &files, &sources, false).unwrap();
    let mut keys: Vec<_> = unsuppressed
        .iter()
        .map(|f| (f.file.as_str(), f.target.as_deref().unwrap_or("")))
        .collect();
    keys.sort();
    assert_eq!(
        keys,
        vec![
            ("src/lib.rs", "entrypoint:PreparedGenericChecks::new"),
            ("tests/live_repo.rs", "analyzer:no-mistakes"),
            ("tests/live_repo.rs", "entrypoint:generate_impacted_checks"),
            ("tests/live_repo.rs", "fs::read_dir"),
        ]
    );

    let deferred = check_rust(&root, &config, &files, &sources, true).unwrap();
    assert_eq!(deferred.findings.len(), 5);

    let fs_findings =
        run_filesystem_rules_with_config_and_snapshot(&root, &config, &files, &snapshot).unwrap();
    assert_eq!(fs_findings.len(), 4);
}

#[test]
fn rust_baseline_fixture_suppresses_matched_and_flags_new_and_stale() {
    let root = rust_fixture("baseline");
    let config = load_v2_config(&root, None).unwrap();
    let snapshot = VisiblePathSnapshot::new(&root);
    let files = discover_with_extensions(&root, &config.filesystem.skip_directories, &["rs"]);
    let sources = snapshot.source_store_for(&root);

    let out = check_rust(&root, &config, &files, &sources, false).unwrap();
    let mut summary: Vec<_> = out
        .findings
        .iter()
        .map(|f| (f.file.as_str(), f.target.as_deref().unwrap_or(""), f.line))
        .collect();
    summary.sort();
    assert_eq!(
        summary,
        vec![
            (".test-no-live-repository-scan-rust-baseline.json", "tests/stale.rs", 8),
            ("tests/baselined.rs", "entrypoint:generate_impacted_checks", 14),
        ]
    );

    // Also cover defer_suppression = true with a baseline present.
    let deferred = check_rust(&root, &config, &files, &sources, true).unwrap();
    assert_eq!(deferred.findings.len(), 2);
}

#[test]
fn missing_baseline_file_returns_error() {
    let root = rust_fixture("pass");
    let mut config = load_v2_config(&root, None).unwrap();
    config
        .rules[0]
        .options
        .as_mapping_mut()
        .unwrap()
        .insert(
            serde_yaml::Value::String("baselineFile".into()),
            serde_yaml::Value::String("missing.json".into()),
        );
    let snapshot = VisiblePathSnapshot::new(&root);
    let files = discover_with_extensions(&root, &config.filesystem.skip_directories, &["rs"]);
    let sources = snapshot.source_store_for(&root);
    assert!(check_rust(&root, &config, &files, &sources, false).is_err());
}

#[test]
fn rust_extended_and_broken_fixtures_cover_variants_and_parse_errors() {
    let ext = rust_fixture("extended");
    let config = load_v2_config(&ext, None).unwrap();
    assert!(has_rust_application(&config));
    assert!(has_typescript_application(&config));
    let snapshot = VisiblePathSnapshot::new(&ext);
    let files = discover_with_extensions(&ext, &config.filesystem.skip_directories, &["rs"]);
    let sources = snapshot.source_store_for(&ext);
    let out = check_rust(&ext, &config, &files, &sources, false).unwrap();
    let targets: Vec<_> = out
        .findings
        .iter()
        .map(|f| f.target.as_deref().unwrap_or(""))
        .collect();
    assert!(targets.contains(&"WalkDir::new"), "{targets:?}");
    assert!(targets.contains(&"WalkBuilder::new"), "{targets:?}");
    assert!(targets.contains(&"glob::glob"), "{targets:?}");
    assert!(targets.contains(&"entrypoint:analyze_method"), "{targets:?}");
    assert!(targets.contains(&"analyzer:no-mistakes"), "{targets:?}");
    assert!(targets.contains(&"fs::read_dir"), "{targets:?}");
    // Four analyzer:no-mistakes (no --root, `--root .`, `--root=.`, and `--root=./fixtures/sample/../..`);
    // explicit fixture `--root &p`, `--root ./fixtures/sample`, `--root=./fixtures/sample`, and `/tmp/fixture` stay clean.
    assert_eq!(targets.iter().filter(|t| **t == "analyzer:no-mistakes").count(), 4, "{targets:?}");

    let escapes: Vec<_> = out.findings.iter().filter(|finding| finding.line >= 95)
        .map(|finding| finding.line).collect();
    assert_eq!(escapes, [95, 96, 97]);

    let broken = rust_fixture("broken");
    let b_config = load_v2_config(&broken, None).unwrap();
    let b_snap = VisiblePathSnapshot::new(&broken);
    let b_files = discover_with_extensions(&broken, &b_config.filesystem.skip_directories, &["rs"]);
    let b_sources = b_snap.source_store_for(&broken);
    let b_out = check_rust(&broken, &b_config, &b_files, &b_sources, false).unwrap();
    assert_eq!(b_out.findings.len(), 1);
    assert_eq!(b_out.findings[0].target.as_deref(), Some("unanalyzable"));
}
