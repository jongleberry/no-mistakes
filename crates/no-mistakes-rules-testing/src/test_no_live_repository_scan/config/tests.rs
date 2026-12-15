use super::{AnalyzerCommand, Enumerator, Language, Options, RuntimeAsset, DEFAULT_FIXTURE_DIRS};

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
        entrypoints: vec![
            "generate_impacted_checks".into(),
            "PreparedGenericChecks::new".into(),
        ],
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
fn options_validate_and_default_fixture_dirs() {
    let valid: Options = serde_yaml::from_str("fixtureDirs: [golden]").unwrap();
    valid.validate().unwrap();
    assert_eq!(valid.fixture_dirs(), ["golden"]);
    assert_eq!(Options::default().fixture_dirs(), DEFAULT_FIXTURE_DIRS);
    for bad in [
        "fixtureDirs: []",
        "fixtureDirs: ['a/b']",
        "enumerators: [{module: ' '}]",
        "enumerators: [{module: fs, export: ''}]",
        "runtimeAssets: [{root: '', reason: why}]",
        "runtimeAssets: [{root: ./, reason: why}]",
        "runtimeAssets: [{root: /abs, reason: why}]",
        "runtimeAssets: [{root: 'a\\\\b', reason: why}]",
        "runtimeAssets: [{root: a/../b, reason: why}]",
        "runtimeAssets: [{root: a, reason: ' '}]",
        "analyzers: [{command: ''}]",
        "analyzers: [{command: a/b}]",
        "analyzers: [{command: widget-audit, args: ['']}]",
    ] {
        let options: Options = serde_yaml::from_str(bad).unwrap();
        assert!(options.validate().is_err(), "{bad}");
    }
    assert!(serde_yaml::from_str::<Options>("unknown: true").is_err());
}
