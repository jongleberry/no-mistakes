use no_mistakes_rule_kernel::baseline::{
    parse_baseline_json, read_baseline_file, relative_baseline_path, relative_baseline_slash_path,
    validate_entry, BaselineEntry, BaselineFile, BaselineIndex, BaselineSource, InvalidBaseline,
    BASELINE_VERSION,
};
use no_mistakes_rule_kernel::source_access::RuleSources;
use std::path::{Path, PathBuf};
use std::sync::Arc;

struct FsSources;

impl RuleSources for FsSources {
    fn read_path(&self, path: &Path) -> Result<Arc<str>, Arc<std::io::Error>> {
        std::fs::read_to_string(path)
            .map(Arc::<str>::from)
            .map_err(Arc::new)
    }

    fn read_source_path(&self, path: &Path) -> Result<Arc<str>, Arc<std::io::Error>> {
        self.read_path(path)
    }
}

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("workspace root")
        .to_path_buf()
}

#[test]
fn relative_baseline_path_accepts_relative_and_rejects_unsafe_paths() {
    assert_eq!(
        relative_baseline_path("complexity", "baselineFile", "a/b.json").unwrap(),
        PathBuf::from("a/b.json")
    );
    assert_eq!(
        relative_baseline_path("complexity", "baselineFile", "./a/b.json").unwrap(),
        PathBuf::from("a/b.json")
    );
    assert_eq!(
        relative_baseline_slash_path("complexity", "baselineFile", "./a/b.json").unwrap(),
        "a/b.json"
    );
    for bad in [
        "",
        "  ",
        "/etc/passwd",
        "C:/foo.json",
        "../a.json",
        "a\\b.json",
        ".",
    ] {
        assert!(
            relative_baseline_path("complexity", "baselineFile", bad).is_err(),
            "expected error for {bad:?}"
        );
        assert!(
            relative_baseline_slash_path("complexity", "baselineFile", bad).is_err(),
            "expected slash error for {bad:?}"
        );
    }
}

#[test]
fn validate_entry_checks_file_symbol_and_max() {
    let valid = BaselineEntry {
        file: "src/app.ts".to_string(),
        symbol: "handleRequest".to_string(),
        max: 18,
        reason: Some("tracked".to_string()),
    };
    validate_entry("complexity", &valid).unwrap();

    for invalid in [
        BaselineEntry {
            file: "../bad.ts".to_string(),
            ..valid.clone()
        },
        BaselineEntry {
            file: "./src/app.ts".to_string(),
            ..valid.clone()
        },
        BaselineEntry {
            symbol: "   ".to_string(),
            ..valid.clone()
        },
        BaselineEntry {
            max: 0,
            ..valid.clone()
        },
    ] {
        assert!(validate_entry("complexity", &invalid).is_err());
    }
}

#[test]
fn parse_baseline_json_rejects_bad_version_and_duplicates() {
    let dup = r#"{"version":1,"entries":[{"file":"a.ts","symbol":"f","max":10},{"file":"a.ts","symbol":"f","max":12}]}"#;
    let err = parse_baseline_json("complexity", dup).unwrap_err();
    assert!(err.is::<InvalidBaseline>());

    let wrong_ver = r#"{"version":99,"entries":[]}"#;
    let err = parse_baseline_json("complexity", wrong_ver).unwrap_err();
    assert!(err.is::<InvalidBaseline>());

    let bad_entry = r#"{"version":1,"entries":[{"file":"a.ts","symbol":"f","max":0}]}"#;
    let err = parse_baseline_json("complexity", bad_entry).unwrap_err();
    assert!(err.is::<InvalidBaseline>());
}

#[test]
fn baseline_index_combines_file_and_inline_and_rejects_collisions() {
    let file_doc = BaselineFile {
        version: BASELINE_VERSION,
        entries: vec![BaselineEntry {
            file: "src/a.ts".to_string(),
            symbol: "alpha".to_string(),
            max: 20,
            reason: None,
        }],
    };
    let inline = vec![BaselineEntry {
        file: "src/b.rs".to_string(),
        symbol: "beta".to_string(),
        max: 18,
        reason: Some("migration".to_string()),
    }];
    let index = BaselineIndex::build("complexity", Some(&file_doc), &inline).unwrap();
    assert_eq!(index.len(), 2);
    assert!(!index.is_empty());
    assert_eq!(
        index.get("src/a.ts", "alpha").unwrap().source,
        BaselineSource::File
    );
    assert_eq!(
        index.get("src/b.rs", "beta").unwrap().source,
        BaselineSource::Inline
    );

    let collision = vec![file_doc.entries[0].clone()];
    assert!(BaselineIndex::build("complexity", Some(&file_doc), &collision).is_err());

    let bad_doc = BaselineFile {
        version: 99,
        entries: Vec::new(),
    };
    assert!(BaselineIndex::build("complexity", Some(&bad_doc), &[]).is_err());

    let bad_inline = vec![BaselineEntry {
        file: "src/b.rs".to_string(),
        symbol: "beta".to_string(),
        max: 0,
        reason: None,
    }];
    assert!(BaselineIndex::build("complexity", None, &bad_inline).is_err());
}

#[test]
fn read_baseline_file_loads_saved_fixtures_via_sources() {
    let root = repo_root();
    let doc = read_baseline_file(
        &root,
        "complexity",
        "fixtures/metrics/complexity/baseline-valid.json",
        &FsSources,
    )
    .unwrap();
    assert_eq!(doc.version, BASELINE_VERSION);
    assert_eq!(doc.entries.len(), 1);
    assert_eq!(doc.entries[0].symbol, "legacyDispatch");

    let err = read_baseline_file(
        &root,
        "complexity",
        "fixtures/metrics/complexity/baseline-invalid-version.json",
        &FsSources,
    )
    .unwrap_err();
    assert!(err.is::<InvalidBaseline>());

    assert!(read_baseline_file(
        &root,
        "complexity",
        "fixtures/metrics/complexity/does-not-exist.json",
        &FsSources,
    )
    .is_err());

    assert!(read_baseline_file(
        &root,
        "complexity",
        "fixtures/metrics/complexity",
        &FsSources,
    )
    .is_err());

    struct FailingSources;
    impl RuleSources for FailingSources {
        fn read_path(&self, _path: &Path) -> Result<Arc<str>, Arc<std::io::Error>> {
            Err(Arc::new(std::io::Error::new(
                std::io::ErrorKind::PermissionDenied,
                "denied",
            )))
        }

        fn read_source_path(&self, path: &Path) -> Result<Arc<str>, Arc<std::io::Error>> {
            self.read_path(path)
        }
    }
    assert!(read_baseline_file(
        &root,
        "complexity",
        "fixtures/metrics/complexity/baseline-valid.json",
        &FailingSources,
    )
    .is_err());
    assert!(parse_baseline_json("complexity", "{not-json").is_err());
    assert!(!InvalidBaseline.to_string().is_empty());
    assert!(relative_baseline_path("complexity", "baselineFile", " a.json").is_err());
    assert!(read_baseline_file(&root, "complexity", "../escape.json", &FsSources).is_err());
    assert!(read_baseline_file(
        &root.join("nonexistent-baseline-root"),
        "complexity",
        "baseline.json",
        &FsSources,
    )
    .is_err());
}
