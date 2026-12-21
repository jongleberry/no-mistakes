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
    assert_eq!(sources.rust_parse_count(), 3);
    let output = check_rust(&root, &config, &files, &sources, false).unwrap();
    assert_eq!(output.findings.len(), 2);
    assert!(output.findings.iter().all(|f| f.file != "src/excluded.rs"));
    assert_eq!(sources.rust_parse_count(), 3);
}

#[test]
fn unprepared_rust_scan_re_parses_selected_files() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/test-no-live-repository-scan/rust/shared")
        .canonicalize()
        .unwrap();
    let config = load_v2_config(&root, None).unwrap();
    let snapshot = VisiblePathSnapshot::new(&root);
    let files = snapshot.paths_for(&root);
    let fresh_sources = snapshot.source_store_for(&root);
    let output = check_rust(&root, &config, &files, &fresh_sources, false).unwrap();
    assert_eq!(output.findings.len(), 2);
    assert_eq!(fresh_sources.rust_parse_count(), 2);
}

#[test]
fn ordinary_then_cargo_consumes_each_projection_once() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/rust-syntax")
        .canonicalize()
        .unwrap();
    let snapshot = VisiblePathSnapshot::new(&root);
    let files = snapshot.paths_for(&root);
    let sources = snapshot.source_store_for(&root);
    let facts =
        crate::codebase::lang_frontends::collect_rust_facts(&root, &files, &[".".into()], &sources);
    assert!(facts.files.contains_key(&root.join("src/broken.rs")));
    for file in facts.files.keys() {
        assert_eq!(
            super::parse(file, &sources).is_some(),
            !file.ends_with("broken.rs")
        );
    }
    assert_eq!(sources.rust_parse_count(), facts.files.len());
}

#[test]
fn rust_test_facts_builds_workspace_aliases_outside_plan_mode_and_reuses_parses() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/rust-workspace-aliases")
        .canonicalize()
        .unwrap();
    let config = load_v2_config(&root, None).unwrap();
    let snapshot = VisiblePathSnapshot::new(&root);
    let files = snapshot.paths_for(&root);
    let sources = snapshot.source_store_for(&root);
    let ordinary = crate::codebase::lang_frontends::collect_rust_facts(
        &root,
        &files,
        &config.tests.rust.packages,
        &sources,
    );
    assert!(ordinary.unread_files.is_empty());
    let ordinary_parses = sources.rust_parse_count();
    let interner = crate::codebase::analysis_session::PathInterner::new();
    let (facts, edges) = super::super::collect(&root, &files, &sources, &interner, false);
    assert!(
        facts
            .workspace_deps
            .packages
            .contains_key(&root.join("crates/app")),
        "workspace_deps must be populated when plan_mode = false"
    );
    let has_edge = |from: &str, to: &str| {
        edges.iter().any(|(src, dst, kind)| {
            *kind == crate::codebase::dependencies::graph::EdgeKind::RustUse
                && src.as_file().is_some_and(|p| p.ends_with(from))
                && dst.as_file().is_some_and(|p| p.ends_with(to))
        })
    };
    assert!(has_edge(
        "crates/app/src/consumer.rs",
        "crates/core/src/entry.rs"
    ));
    assert!(has_edge(
        "crates/app/src/consumer.rs",
        "crates/core/src/sub.rs"
    ));
    assert!(has_edge(
        "crates/app/src/consumer.rs",
        "crates/dup-a/src/lib.rs"
    ));
    assert!(has_edge(
        "crates/app/src/consumer.rs",
        "crates/dup-b/src/lib.rs"
    ));
    assert!(has_edge(
        "crates/app/scripts/gen.rs",
        "crates/codegen/src/lib.rs"
    ));
    assert!(
        !has_edge("crates/excluded/src/lib.rs", "crates/core/src/entry.rs"),
        "excluded workspace member must not inherit workspace dependencies"
    );
    // Only the two outside-configured-scope .rs files (unconfigured + excluded)
    // should be parsed additionally when rust_test_facts scans the full repo.
    assert_eq!(sources.rust_parse_count(), ordinary_parses + 2);
}

#[test]
fn ordinary_workspace_respects_exclude_and_reports_broken_manifest() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/rust-workspace-aliases")
        .canonicalize()
        .unwrap();
    let snapshot = VisiblePathSnapshot::new(&root);
    let files = snapshot.paths_for(&root);
    let sources = snapshot.source_store_for(&root);
    let facts =
        crate::codebase::lang_frontends::collect_rust_facts(&root, &files, &[".".into()], &sources);
    assert!(facts
        .files
        .keys()
        .all(|p| !p.ends_with("crates/excluded/src/lib.rs")));
    assert!(facts
        .files
        .keys()
        .any(|p| p.ends_with("crates/core/src/entry.rs")));

    let broken = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/rust-workspace-aliases-broken")
        .canonicalize()
        .unwrap();
    let broken_snap = VisiblePathSnapshot::new(&broken);
    let broken_files = broken_snap.paths_for(&broken);
    let broken_sources = broken_snap.source_store_for(&broken);
    let broken_facts = crate::codebase::lang_frontends::collect_rust_facts(
        &broken,
        &broken_files,
        &[".".into()],
        &broken_sources,
    );
    assert!(
        broken_facts
            .unread_files
            .contains(&broken.join("Cargo.toml")),
        "unparseable Cargo.toml must be reported in unread_files: {:?}",
        broken_facts.unread_files
    );
}
