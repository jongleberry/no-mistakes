use crate::codebase::rules::test_no_live_repository_scan::{check_rust, prepare_rust_scans};
use crate::codebase::ts_source::VisiblePathSnapshot;
use crate::config::v2::load_v2_config;
use std::path::PathBuf;

#[test]
fn shared_rust_syntax_preserves_scope_and_parse_failures() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/test-no-live-repository-scan/rust/shared")
        .canonicalize()
        .unwrap();
    let config = load_v2_config(&root, None).unwrap();
    let snapshot = VisiblePathSnapshot::new(&root);
    let files = snapshot.paths_for(&root);
    let sources = snapshot.source_store_for(&root);
    prepare_rust_scans(&root, &config, &files, &sources).unwrap();
    let scans = sources.rust_scans.get().unwrap();
    let key = &config.rules[0].options;
    for (name, valid, selected) in [
        ("lib.rs", true, true),
        ("broken.rs", false, true),
        ("excluded.rs", true, false),
    ] {
        let file = root.join("src").join(name);
        assert!(scans.output(&root, &file, key).is_none());
        assert_eq!(super::parse(&file, &sources).is_some(), valid);
        assert_eq!(scans.output(&root, &file, key).is_some(), selected);
    }
    let output = check_rust(&root, &config, &files, &sources, false).unwrap();
    assert_eq!(output.findings.len(), 2);
    assert!(output.findings.iter().all(|f| f.file != "src/excluded.rs"));
}
