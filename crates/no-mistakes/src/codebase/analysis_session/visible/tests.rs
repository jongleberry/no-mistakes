use super::*;

fn fixture_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/parser-count/signature-impact")
        .canonicalize()
        .unwrap()
}

#[test]
fn content_fingerprint_collisions_still_require_exact_membership() {
    let root = fixture_root();
    let visible = crate::fx::PathSet::from_iter([root.join("consumer.mts")]);
    let wrong = Arc::new(PreparedVisible::new(crate::fx::PathSet::from_iter([
        root.join("utils.mts")
    ])));
    let session = AnalysisSession::disabled();
    assert!(session.visible_scopes().first.set(wrong.clone()).is_ok());
    // Force a collision bucket, without depending on the hasher's current bits.
    session
        .visible_scopes()
        .buckets()
        .insert(registry::visible_fingerprint(&visible), vec![wrong.clone()]);
    let prepared = session.prepared_visible(&visible);
    assert!(!Arc::ptr_eq(&prepared, &wrong));
    assert!(prepared.contains_visible(&root.join("consumer.mts")));
    assert!(!prepared.contains_visible(&root.join("utils.mts")));
    assert!(Arc::ptr_eq(&prepared, &session.prepared_visible(&visible)));
}

#[test]
fn canonical_aliases_and_read_failures_are_shared_without_widening_raw_scopes() {
    let root =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/tsconfig/symlink-workspace");
    let lexical = crate::codebase::ts_resolver::normalize_path(&root.join("link/src/value.ts"));
    let real = lexical.canonicalize().unwrap();
    let missing = lexical.with_file_name("missing.ts");
    let visible = crate::fx::PathSet::from_iter([lexical.clone(), missing.clone()]);
    let observer = crate::diagnostics::InvocationObserver::new(true);
    let session = AnalysisSession::new(Some(observer.clone()));
    let raw = session.prepared_visible(&visible);
    let normalized = session.normalized_visible(&visible);
    assert!(Arc::ptr_eq(
        raw.normalized_cell().get().unwrap(),
        normalized.paths_arc()
    ));
    assert!(raw.contains_visible(&lexical));
    assert!(!raw.contains_visible(&real));
    assert!(normalized.contains_visible(&real));
    assert!(normalized.contains_visible(&missing));
    assert!(Arc::ptr_eq(
        &normalized,
        &session.normalized_visible(&visible)
    ));
    assert!(Arc::ptr_eq(
        &normalized,
        &session.normalized_visible(normalized.as_ref())
    ));
    // Ownership selection uses the same request alias, even through Arc forwarding.
    let alias =
        no_mistakes_ts_analysis::ts_resolver::ResolverSession::importer_alias(&session, &lexical);
    assert_eq!(
        alias.as_deref(),
        (real != lexical).then_some(real.as_path())
    );
    let mut expected = vec![lexical, real, missing.clone()];
    expected.sort();
    assert_eq!(normalized.visible_cache_key(), expected);
    assert_eq!(
        observer.snapshot().work["resolver.visible_normalizations"],
        1
    );
    assert!(session
        .visible_scopes()
        .canonical
        .get(missing.as_path())
        .is_some_and(|entry| entry.value().is_none()));
    // Set iteration order determines whether the missing sibling sees a verified parent.
    let initial_calls = observer.snapshot().work["resolver.visible_canonicalize_calls"];
    session.normalized_visible(&crate::fx::PathSet::from_iter([missing]));
    assert_eq!(
        observer.snapshot().work["resolver.visible_canonicalize_calls"],
        initial_calls
    );
}

#[test]
fn ordinary_paths_retain_no_duplicate_canonical_text_and_unused_requests_stay_lazy() {
    let root = fixture_root();
    let session = AnalysisSession::disabled();
    assert!(session.visible_scopes.get().is_none());
    session.read_source(&root.join("consumer.mts")).unwrap();
    assert!(session.visible_scopes.get().is_none());
    let visible =
        crate::fx::PathSet::from_iter([root.join("consumer.mts"), root.join("utils.mts")]);
    let prepared = session.normalized_visible(&visible);
    assert!(prepared.contains_visible(&root.join("utils.mts")));
    assert!(session.visible_scopes().scopes.get().is_none());
    assert_eq!(session.visible_scopes().canonical.len(), 2);
    assert!(session
        .visible_scopes()
        .canonical
        .iter()
        .all(|entry| entry.value().is_none()));
}

#[test]
fn inventory_canonical_keys_borrow_frozen_text_and_match_explicit_path_keys() {
    let root = fixture_root();
    let session = AnalysisSession::disabled();
    session.visible_paths(&root);
    let inventory = session
        .existing_sources_for(&root)
        .unwrap()
        .inventory()
        .paths();
    let target = root.join("utils.mts");
    let visible = crate::fx::PathSet::from_iter([target.clone()]);
    session.normalized_visible(&visible);
    let canonical = &session.visible_scopes().canonical;
    assert!(canonical.iter().all(|entry| matches!(
        entry.key(), canonical::CanonicalPath::Inventory(paths, _) if Arc::ptr_eq(paths, &inventory)
    )));
    // Explicit-path and inventory keys must find the same lexical failure/success entry.
    canonical
        .entry(canonical::CanonicalPath::Owned(target))
        .or_insert(None);
    assert_eq!(canonical.len(), 1);
}

#[test]
fn lexical_parent_components_keep_the_raw_and_normalized_projections_separate() {
    let root = fixture_root();
    let lexical = root.join("../signature-impact/utils.mts");
    let visible = crate::fx::PathSet::from_iter([lexical.clone()]);
    let session = AnalysisSession::disabled();
    let raw = session.prepared_visible(&visible);
    let normalized = session.normalized_visible(&visible);
    assert!(raw.contains_visible(&lexical));
    assert!(!raw.contains_visible(&root.join("utils.mts")));
    assert!(normalized.contains_visible(&root.join("utils.mts")));
    assert!(!normalized.contains_visible(&lexical));
}

#[test]
fn prepared_owner_retains_the_existing_path_storage() {
    let root = fixture_root();
    let owner = Arc::new(PreparedVisible::new(crate::fx::PathSet::from_iter([
        root.join("consumer.mts"),
        root.join("utils.mts"),
    ])));
    let session = AnalysisSession::disabled();
    let borrowed = &owner;
    let retained = session.prepared_visible(&borrowed);
    // Runner preparation already owns this immutable set; copying it would
    // retain a second repository-sized allocation for the rest of the request.
    assert!(Arc::ptr_eq(owner.paths_arc(), retained.paths_arc()));
    let normalized = session.normalized_visible(&owner);
    assert!(Arc::ptr_eq(owner.paths_arc(), normalized.paths_arc()));
}

#[test]
fn sibling_files_reuse_a_verified_parent_prefix() {
    let root = fixture_root();
    let first = root.join("consumer.mts");
    let second = root.join("utils.mts");
    let observer = crate::diagnostics::InvocationObserver::new(true);
    let session = AnalysisSession::new(Some(observer.clone()));
    let normalized = crate::codebase::ts_resolver::normalize_path(&second);
    let expected_calls = if no_mistakes_invocation::platform::path::metadata_proves_path_spelling()
    {
        1
    } else {
        2
    };
    session.normalized_visible(&crate::fx::PathSet::from_iter([first]));
    assert_eq!(
        observer.snapshot().work["resolver.visible_canonicalize_calls"],
        1
    );
    let prepared = session.normalized_visible(&crate::fx::PathSet::from_iter([second.clone()]));
    assert_eq!(
        observer.snapshot().work["resolver.visible_canonicalize_calls"],
        expected_calls
    );
    assert_eq!(prepared.visible_cache_key(), vec![second.clone()]);
    assert_eq!(
        crate::codebase::ts_resolver::canonical_alias(&second, &normalized),
        None
    );
}

#[test]
fn symlink_parent_alias_matches_full_canonicalize() {
    let root =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/tsconfig/symlink-workspace");
    let link = root.join("link");
    let lexical = crate::codebase::ts_resolver::normalize_path(
        &root.join("link").join("src").join("value.ts"),
    );
    let sibling = crate::codebase::ts_resolver::normalize_path(
        &root.join("link").join("src").join("entry.ts"),
    );
    let missing = lexical.with_file_name("missing.ts");
    let observer = crate::diagnostics::InvocationObserver::new(true);
    let session = AnalysisSession::new(Some(observer.clone()));
    let visible = crate::fx::PathSet::from_iter([
        link.clone(),
        lexical.clone(),
        sibling.clone(),
        missing.clone(),
    ]);
    let normalized = session.normalized_visible(&visible);
    let mut expected_keys = std::collections::BTreeSet::new();
    for path in [&link, &lexical, &sibling, &missing] {
        let normalized_path = crate::codebase::ts_resolver::normalize_path(path);
        expected_keys.insert(normalized_path.clone());
        if let Some(alias) = crate::codebase::ts_resolver::canonical_alias(path, &normalized_path) {
            expected_keys.insert(alias.as_ref().to_path_buf());
        }
    }
    assert_eq!(
        normalized.visible_cache_key(),
        expected_keys.into_iter().collect::<Vec<_>>()
    );
    let calls = observer.snapshot().work["resolver.visible_canonicalize_calls"];
    if no_mistakes_invocation::platform::path::metadata_proves_path_spelling() {
        assert!(calls < 4, "prefix reuse should skip a sibling canonicalize");
    } else {
        assert_eq!(calls, 4);
    }
}

#[test]
fn rejected_suffix_falls_back_to_canonicalize() {
    let root = crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/tsconfig/symlink-workspace")
            .canonicalize()
            .unwrap(),
    );
    let observer = crate::diagnostics::InvocationObserver::new(true);
    let session = AnalysisSession::new(Some(observer.clone()));
    let calls = || {
        observer
            .snapshot()
            .work
            .get("resolver.visible_canonicalize_calls")
            .copied()
            .unwrap_or(0)
    };
    let reuse = no_mistakes_invocation::platform::path::metadata_proves_path_spelling();

    let real_entry = root.join("real").join("src").join("entry.ts");
    let primed = session.normalized_visible(&crate::fx::PathSet::from_iter([real_entry.clone()]));
    assert_eq!(calls(), 1);
    assert_eq!(primed.visible_cache_key(), vec![real_entry.clone()]);

    // Control: NotFound under a verified prefix skips canonicalize where reuse is enabled.
    let before = calls();
    let missing = root.join("real").join("src").join("missing.ts");
    let missing_out = session.normalized_visible(&crate::fx::PathSet::from_iter([missing.clone()]));
    assert_eq!(calls() - before, u64::from(!reuse));
    assert_eq!(missing_out.visible_cache_key(), vec![missing]);

    // Symlink in suffix under verified root must fall back to canonicalize.
    let before = calls();
    let link_entry = root.join("link").join("src").join("entry.ts");
    let link_out = session.normalized_visible(&crate::fx::PathSet::from_iter([link_entry.clone()]));
    assert_eq!(calls() - before, 1);
    let mut expected_link = vec![link_entry, real_entry];
    expected_link.sort();
    assert_eq!(link_out.visible_cache_key(), expected_link);

    // ParentDir (`..`) under verified link/src must fall back to canonicalize.
    let before = calls();
    let parent_dot = root
        .join("link")
        .join("src")
        .join("..")
        .join("src")
        .join("value.ts");
    let dot_out = session.normalized_visible(&crate::fx::PathSet::from_iter([parent_dot.clone()]));
    assert_eq!(calls() - before, 1);
    let mut expected_dot = vec![
        crate::codebase::ts_resolver::normalize_path(&parent_dot),
        root.join("real").join("src").join("value.ts"),
    ];
    expected_dot.sort();
    assert_eq!(dot_out.visible_cache_key(), expected_dot);

    // Non-NotFound IO errors (ENOTDIR, ENAMETOOLONG) under verified real/src must fall back.
    let not_dir = root
        .join("real")
        .join("src")
        .join("value.ts")
        .join("nested.ts");
    let too_long = root.join("real").join("src").join("a".repeat(300));
    for rejected in [not_dir, too_long] {
        let before = calls();
        let out = session.normalized_visible(&crate::fx::PathSet::from_iter([rejected.clone()]));
        assert_eq!(calls() - before, 1, "{rejected:?}");
        assert_eq!(out.visible_cache_key(), vec![rejected]);
    }
}

#[test]
fn standalone_prepared_normalization_reuses_unchanged_path_storage() {
    let root = fixture_root();
    let owner = PreparedVisible::new(crate::fx::PathSet::from_iter([root.join("utils.mts")]));
    assert!(Arc::ptr_eq(owner.paths_arc(), &owner.normalized_visible()));
}

#[test]
fn prepared_visible_counts_real_preparations_separately_from_lookups() {
    let root = fixture_root();
    let scope_a = crate::fx::PathSet::from_iter([root.join("consumer.mts")]);
    let scope_b = crate::fx::PathSet::from_iter([root.join("utils.mts")]);
    let observer = crate::diagnostics::InvocationObserver::new(true);
    let session = AnalysisSession::new(Some(observer.clone()));
    let counts = || {
        let work = observer.snapshot().work;
        (
            work.get("resolver.visible_preparation_requests")
                .copied()
                .unwrap_or(0),
            work.get("resolver.visible_preparations")
                .copied()
                .unwrap_or(0),
        )
    };

    let first = session.prepared_visible(&scope_a);
    assert_eq!(counts(), (1, 1));
    let first_hit = session.prepared_visible(&scope_a);
    assert!(Arc::ptr_eq(&first, &first_hit));
    assert_eq!(counts(), (2, 1));

    let second = session.prepared_visible(&scope_b);
    assert!(!Arc::ptr_eq(&first, &second));
    assert_eq!(counts(), (3, 2));
    let second_hit = session.prepared_visible(&scope_b);
    assert!(Arc::ptr_eq(&second, &second_hit));
    assert_eq!(counts(), (4, 2));
}
