use crate::codebase::ts_source::VisiblePathSnapshot;
use crate::config::v2::load_v2_config;
use std::path::PathBuf;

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
    let (facts, edges) =
        super::super::collect(&root, &files, &sources, &interner, false, false, None);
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

#[test]
fn unreadable_cargo_manifests_record_unread_sources_and_errors() {
    use crate::codebase::lang_frontends::source_text::SourceLanguage;
    let base = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/unreadable-cargo-workspace")
        .canonicalize()
        .unwrap();
    let root = base.join("fixture");
    let app_manifest = root.join("crates/app/Cargo.toml");
    let app_lib = root.join("crates/app/src/lib.rs");
    let broken_manifest = root.join("crates/broken/Cargo.toml");
    let broken_lib = root.join("crates/broken/src/lib.rs");
    let root_manifest = root.join("Cargo.toml");
    let files = vec![
        app_manifest.clone(),
        app_lib.clone(),
        broken_manifest.clone(),
        broken_lib.clone(),
        root_manifest.clone(),
    ];
    let sources = crate::codebase::ts_source::SourceStore::new(std::sync::Arc::new(
        crate::codebase::ts_source::FileInventory::from_paths(&files),
    ));

    // `invocations::collect_rust_invocations` records unreadable package Cargo.toml.
    let interner = crate::codebase::analysis_session::PathInterner::new();
    let inv = super::super::invocations::collect_rust_invocations(
        &root,
        &files,
        &["crates/broken".into(), "crates/missing".into()],
        &sources,
        crate::codebase::dependencies::graph::CallTraversal::Direct,
        &interner,
    );
    assert!(
        inv.parse_errors.contains_key(&broken_manifest),
        "{:?}",
        inv.parse_errors
    );
    assert!(sources
        .unread_sources(|p, lang| p == broken_manifest && lang == SourceLanguage::Rust)
        .contains_key(&broken_manifest));

    // `manifest_files::prepare` records unreadable Cargo.toml.
    let mf_sources = crate::codebase::ts_source::SourceStore::new(std::sync::Arc::new(
        crate::codebase::ts_source::FileInventory::from_paths(&files),
    ));
    let mut facts = super::super::RustTestFacts::default();
    let _ = super::super::manifest_files::prepare(&root, &files, &mf_sources, false, &mut facts);
    assert!(facts.failed_manifests.contains(&root_manifest));
    assert!(mf_sources
        .unread_sources(|p, lang| p == root_manifest && lang == SourceLanguage::Rust)
        .contains_key(&root_manifest));

    // `ordinary_workspace` records unreadable ancestor Cargo.toml even when omitted from `all_files`.
    let partial_files = vec![app_manifest, app_lib];
    let ow_sources = crate::codebase::ts_source::SourceStore::new(std::sync::Arc::new(
        crate::codebase::ts_source::FileInventory::from_paths(&partial_files),
    ));
    let ws = super::super::ordinary_workspace(
        &root,
        &partial_files,
        &[root.join("crates/app")],
        &["crates/app".into()],
        &ow_sources,
    );
    assert!(ws.failed_manifests.contains(&root_manifest));
    assert!(ow_sources
        .unread_sources(|p, lang| p == root_manifest && lang == SourceLanguage::Rust)
        .contains_key(&root_manifest));

    // Clean twin records no unread sources and no failed manifests.
    let clean = base.join("clean");
    let clean_files = vec![
        clean.join("crates/app/Cargo.toml"),
        clean.join("crates/app/src/lib.rs"),
        clean.join("crates/broken/Cargo.toml"),
        clean.join("crates/broken/src/lib.rs"),
        clean.join("Cargo.toml"),
    ];
    let clean_sources = crate::codebase::ts_source::SourceStore::new(std::sync::Arc::new(
        crate::codebase::ts_source::FileInventory::from_paths(&clean_files),
    ));
    let clean_inv = super::super::invocations::collect_rust_invocations(
        &clean,
        &clean_files,
        &["crates/broken".into()],
        &clean_sources,
        crate::codebase::dependencies::graph::CallTraversal::Direct,
        &interner,
    );
    assert!(
        clean_inv.parse_errors.is_empty(),
        "{:?}",
        clean_inv.parse_errors
    );
    let mut clean_facts = super::super::RustTestFacts::default();
    let _ = super::super::manifest_files::prepare(
        &clean,
        &clean_files,
        &clean_sources,
        false,
        &mut clean_facts,
    );
    assert!(
        clean_facts.failed_manifests.is_empty(),
        "{:?}",
        clean_facts.failed_manifests
    );
    assert!(clean_sources.unread_sources(|_, _| true).is_empty());
}
