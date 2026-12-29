use super::*;
use no_mistakes_core::codebase::analysis_session::AnalysisSession;
use no_mistakes_core::config::v2::schema::RuleScope;

fn fixture(scenario: &str) -> PathBuf {
    no_mistakes_core::test_support::fixture_root("postgres-lock-inventory-core").join(scenario)
}

fn report(scenario: &str, paths: &[&str]) -> LockInventoryReport {
    report_with_prepared_facts(scenario, paths, |_, _, _| {})
}

fn report_with_prepared_facts(
    scenario: &str,
    paths: &[&str],
    inspect: impl FnOnce(&Path, &CheckFactMap, &NoMistakesConfig),
) -> LockInventoryReport {
    let root = fixture(scenario);
    let files: Vec<_> = paths.iter().map(|file| root.join(file)).collect();
    let mut config = NoMistakesConfig::default();
    config.rules.push(RuleDef {
        rule: RULE_ID.into(),
        scope: Some(RuleScope::Repository),
        options: crate::tests::fixture_rule_options(
            "importSpecifier: '@example/db'\nhelpers: [reserveJob]",
        ),
        ..Default::default()
    });
    let sources = super::super::source_store_for_files(&files);
    let facts = no_mistakes_core::codebase::rules::prepare_sql_rule_facts(
        &root, &config, &files, &sources, RULE_ID,
    )
    .expect("prepare inventory fixture");
    inspect(&root, &facts, &config);
    inventory_with_files_sources_and_facts(&root, &config, &files, &sources, &facts)
        .expect("collect inventory fixture")
}

fn baseline(report: &LockInventoryReport) -> LockInventoryBaseline {
    LockInventoryBaseline {
        sites: report
            .sites
            .iter()
            .map(|site| LockInventoryBaselineSite {
                file: site.file.clone(),
                category: site.category.clone(),
                key: site.key.clone(),
            })
            .collect(),
        unanalyzed: Vec::new(),
    }
}

#[test]
fn fingerprints_survive_movement_comments_and_whitespace() {
    crate::tests::install_for_test();
    let paths = ["locks.sql", "queries.ts"];
    let before = report("before", &paths);
    let mut moved = report("moved", &paths);
    assert!(before.unanalyzed.is_empty());
    assert!(moved.unanalyzed.is_empty());
    assert_eq!(before.counts["for-update"], 2);
    assert_eq!(before.counts["for-key-share"], 1);
    assert_eq!(before.counts["for-share"], 1);
    assert_eq!(before.counts["helper"], 3);
    assert_eq!(before.counts, moved.counts);
    let keys: BTreeSet<_> = before.sites.iter().map(|site| &site.key).collect();
    assert_eq!(keys.len(), before.sites.len());
    moved.added.clear();
    baseline::compare(&mut moved, Some(&baseline(&before)));
    assert!(moved.added.is_empty());
    assert!(moved.removed.is_empty());
}

#[test]
fn substitutes_by_identity_and_defers_removals_when_incomplete() {
    crate::tests::install_for_test();
    let before = report("before", &["locks.sql"]);
    let baseline = baseline(&before);
    let mut replaced = report("replaced", &["locks.sql"]);
    replaced.added.clear();
    baseline::compare(&mut replaced, Some(&baseline));
    assert_eq!(before.counts, replaced.counts);
    assert_eq!(replaced.added.len(), 1);
    assert_eq!(replaced.removed.len(), 1);
    assert_eq!(findings::report_findings(replaced).len(), 2);

    let mut incomplete = report("incomplete", &["queries.ts"]);
    incomplete.added.clear();
    baseline::compare(&mut incomplete, Some(&baseline));
    assert_eq!(incomplete.unanalyzed.len(), 1);
    assert_eq!(incomplete.added.len(), 1);
    assert!(incomplete.removed.is_empty());
}

#[test]
fn reused_imported_sql_uses_each_executor_location_and_callbacks_count_only_calls() {
    crate::tests::install_for_test();
    use no_mistakes_core::codebase::postgres::statements::SqlFactSite;

    let report = report_with_prepared_facts(
        "imported",
        &["queries.mts", "lock-clause.mts"],
        |root, facts, config| {
            let options = CompiledOptions::from_rule(&config.rules[0]).unwrap();
            let statements = facts
                .postgres_statements(&root.join("queries.mts"), Some(&options.embedded))
                .unwrap();
            let origin = statements
                .iter()
                .filter_map(|statement| statement.variant_locations.as_ref())
                .find(|locations| locations.original_call_line == 29)
                .and_then(|locations| locations.position(SqlFactSite::Function(0)))
                .expect("prepared imported SQL helper position");
            assert_eq!(
                origin.source_path.as_deref(),
                Some(root.join("lock-clause.mts").as_path())
            );
            assert_eq!(origin.source_line, 5);
        },
    );
    assert!(report.unanalyzed.is_empty(), "{:?}", report.unanalyzed);
    assert_eq!(report.counts["for-update"], 3);
    assert_eq!(report.counts["helper"], 4);
    let helper_sites: Vec<_> = report
        .sites
        .iter()
        .filter(|site| site.category == "helper")
        .map(|site| (site.file.as_str(), site.line))
        .collect();
    assert_eq!(
        helper_sites,
        [
            ("queries.mts", 25),
            ("queries.mts", 29),
            ("queries.mts", 32),
            ("queries.mts", 35)
        ]
    );
    let executor_sites: Vec<_> = report
        .sites
        .iter()
        .filter(|site| site.category == "for-update")
        .map(|site| (site.file.as_str(), site.line))
        .collect();
    assert_eq!(
        executor_sites,
        [
            ("queries.mts", 10),
            ("queries.mts", 16),
            ("queries.mts", 22)
        ]
    );
}

#[test]
fn distinct_imported_helpers_in_complete_alternatives_keep_both_sites() {
    crate::tests::install_for_test();
    let report = report("imported", &["alternatives.mts", "lock-clause.mts"]);
    assert!(report.unanalyzed.is_empty(), "{:?}", report.unanalyzed);
    let sites: Vec<_> = report
        .sites
        .iter()
        .map(|site| (site.file.as_str(), site.line, site.category.as_str()))
        .collect();
    assert_eq!(sites, [("alternatives.mts", 5, "helper"); 2]);
    assert_ne!(report.sites[0].key, report.sites[1].key);
}

#[test]
fn scopes_helper_only_and_native_applications_to_their_own_baselines() {
    crate::tests::install_for_test();
    let root = fixture("scoped");
    let standalone = no_mistakes_core::postgres_lock_inventory::run(
        &no_mistakes_core::postgres_lock_inventory::PostgresLockInventoryOptions {
            root: root.clone(),
            config: Some("config.yml".into()),
            write_baseline: false,
        },
    );
    assert!(standalone.unwrap_err().to_string().contains("exactly one"));
    let files = ["app.ts", "excluded.ts", "locks.sql", "excluded.sql"].map(|file| root.join(file));
    let session = AnalysisSession::new(None);
    let config = session
        .config(&root, Some(Path::new("config.yml")))
        .unwrap();
    assert_eq!(
        no_mistakes_core::codebase::postgres::helper_call_site_files(&root, &config, &files)
            .unwrap(),
        vec![root.join("app.ts")]
    );
    let sources = super::super::source_store_for_files(&files);
    let facts = no_mistakes_core::codebase::rules::prepare_sql_rule_facts(
        &root, &config, &files, &sources, RULE_ID,
    )
    .unwrap();
    let check =
        |config| check_with_files_sources_and_facts(&root, config, &files, &sources, &facts);
    let findings = check(&config).unwrap();
    let sites: Vec<_> = findings
        .iter()
        .map(|finding| (finding.file.as_str(), finding.target.as_deref().unwrap()))
        .collect();
    assert_eq!(
        sites,
        [
            ("app.ts", "helper"),
            ("helpers.json", "stale-baseline"),
            ("locks.sql", "for-update")
        ]
    );

    let mut duplicate = config.as_ref().clone();
    duplicate.rules[1].options["baselineFile"] = serde_yaml::Value::String("./helpers.json".into());
    assert!(check(&duplicate)
        .unwrap_err()
        .to_string()
        .contains("distinct"));
}

#[test]
fn records_unparseable_typescript_as_an_inventory_gap() {
    crate::tests::install_for_test();
    let report = report("variants", &["broken.ts"]);
    assert!(report.sites.is_empty());
    assert_eq!(report.unanalyzed.len(), 1);
    assert_eq!(
        (
            report.unanalyzed[0].file.as_str(),
            report.unanalyzed[0].line,
            report.unanalyzed[0].reason.as_str(),
        ),
        ("broken.ts", 1, "TypeScript source could not be analyzed")
    );
}

#[test]
fn invalid_baseline_records_a_finding_and_other_inventory_applications_continue() {
    crate::tests::install_for_test();
    let root = fixture("invalid-baselines");
    let config = AnalysisSession::new(None)
        .config(&root, Some(Path::new("invalid-schema.yml")))
        .unwrap();
    let findings = check_with_files(&root, &config, &[root.join("locks.sql")]).unwrap();
    let targets: Vec<_> = findings
        .iter()
        .map(|finding| {
            (
                finding.file.as_str(),
                finding.line,
                finding.target.as_deref(),
            )
        })
        .collect();
    assert_eq!(
        targets,
        [
            ("locks.sql", 1, Some("for-update")),
            ("wrong-schema.json", 1, Some("invalid-baseline")),
        ]
    );
}

#[cfg(unix)]
#[test]
fn baseline_path_with_a_regular_file_parent_propagates_the_filesystem_error() {
    crate::tests::install_for_test();
    let root = fixture("invalid-baselines");
    let config = AnalysisSession::new(None)
        .config(&root, Some(Path::new("unreachable-path.yml")))
        .unwrap();
    let error = check_with_files(&root, &config, &[root.join("locks.sql")]).unwrap_err();
    assert_eq!(
        error
            .downcast_ref::<std::io::Error>()
            .map(std::io::Error::kind),
        Some(std::io::ErrorKind::NotADirectory)
    );
}

#[test]
fn cached_baseline_read_failure_keeps_its_io_cause() {
    crate::tests::install_for_test();
    let saved =
        no_mistakes_core::test_support::materialize_saved_fixture(&fixture("invalid-baselines"));
    let root = saved.path();
    let baseline_path = root.join("empty.json");
    let moved = root.join("parked.json");
    let sources = super::super::source_store_for_files(std::slice::from_ref(&baseline_path));
    std::fs::rename(&baseline_path, &moved).unwrap();
    let io = sources.read_path(&baseline_path).unwrap_err();
    assert_eq!(io.kind(), std::io::ErrorKind::NotFound);
    std::fs::rename(&moved, &baseline_path).unwrap();

    let error = baseline::read_baseline(root, "empty.json", &sources).unwrap_err();
    assert!(error.downcast_ref::<baseline::InvalidBaseline>().is_none());
    let Some(cause) = error.downcast_ref::<std::sync::Arc<std::io::Error>>() else {
        panic!("expected the cached I/O error: {error:#}");
    };
    assert!(std::sync::Arc::ptr_eq(cause, &io));
}

#[test]
fn baseline_unanalyzed_ratchets_counts_and_default_mode_prunes_stale_entries() {
    crate::tests::install_for_test();
    let mut initial = report("incomplete", &["queries.ts"]);
    initial.baseline_unanalyzed = true;
    initial.added.clear();
    let saved = LockInventoryBaseline {
        sites: initial
            .sites
            .iter()
            .map(|site| LockInventoryBaselineSite {
                file: site.file.clone(),
                category: site.category.clone(),
                key: site.key.clone(),
            })
            .collect(),
        unanalyzed: initial.unanalyzed_baseline_entries(),
    };
    baseline::compare(&mut initial, Some(&saved));
    assert!(initial.is_clean());
    assert!(findings::report_findings(initial).is_empty());

    let mut default_clean = report("before", &["locks.sql"]);
    default_clean.added.clear();
    let stale_default = LockInventoryBaseline {
        sites: default_clean
            .sites
            .iter()
            .map(|site| LockInventoryBaselineSite {
                file: site.file.clone(),
                category: site.category.clone(),
                key: site.key.clone(),
            })
            .collect(),
        unanalyzed: vec![LockInventoryBaselineUnanalyzed {
            key: None,
            line: None,
            file: "queries.ts".into(),
            reason: "executor SQL could not be resolved".into(),
            count: 2,
        }],
    };
    baseline::compare(&mut default_clean, Some(&stale_default));
    assert!(!default_clean.is_clean());
    assert_eq!(default_clean.unanalyzed_removed.len(), 1);
    let stale_findings = findings::report_findings(default_clean);
    assert_eq!(stale_findings.len(), 1);
    assert_eq!(
        stale_findings[0].1.target.as_deref(),
        Some("stale-baseline")
    );
    assert!(stale_findings[0].1.message.contains("2 fewer unanalyzed"));
}

#[test]
fn invalid_baseline_rejects_zero_source_lines() {
    crate::tests::install_for_test();
    let root = fixture("invalid-baselines");
    let config = AnalysisSession::new(None)
        .config(&root, Some(Path::new("zero-line.yml")))
        .unwrap();
    let findings = check_with_files(&root, &config, &[root.join("locks.sql")]).unwrap();
    assert_eq!(findings.len(), 1, "{findings:?}");
    assert_eq!(findings[0].target.as_deref(), Some("invalid-baseline"));
    assert!(findings[0]
        .message
        .contains("baseline unanalyzed line must be positive"));
}

#[test]
fn routine_reasons_stay_local_and_configured_helpers_keep_a_gap() {
    crate::tests::install_for_test();
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-lock-inventory/fixture/routine-reasons");
    let session = AnalysisSession::new(None);
    let config = session
        .config(&root, Some(Path::new(".no-mistakes.yml")))
        .unwrap();
    let files = [root.join("locks.sql")];
    let sources = super::super::source_store_for_files(&files);
    let facts = no_mistakes_core::codebase::rules::prepare_sql_rule_facts(
        &root, &config, &files, &sources, RULE_ID,
    )
    .unwrap();
    let report =
        inventory_with_files_sources_and_facts(&root, &config, &files, &sources, &facts).unwrap();
    assert_eq!(report.reason_counts["ux"], 1);
    assert_eq!(report.sites[0].reason_category.as_deref(), Some("ux"));
    assert_eq!(report.unmarked.len(), 1);
    assert_eq!(report.unmarked[0].line, 7);
    assert_eq!(report.unanalyzed.len(), 1);
    assert_eq!(report.unanalyzed[0].line, 9);
    let findings =
        super::super::postgres_lock_reason::check_with_files(&root, &config, &files).unwrap();
    assert_eq!(
        findings
            .iter()
            .filter(|finding| finding
                .message
                .contains("stored routine body could not be resolved"))
            .count(),
        1
    );
}

#[test]
fn constant_text_choices_resolve_through_helper_calls() {
    crate::tests::install_for_test();
    let r = report(
        "constant-choices",
        &["queries.ts", "cross.ts", "filters.ts"],
    );
    let has = |file: Option<&str>, line, cat| {
        r.sites
            .iter()
            .any(|s| file.is_none_or(|f| s.file == f) && s.line == line && s.category == cat)
    };
    assert!(
        r.unanalyzed.iter().all(|s| !matches!(s.line, 41 | 49 | 57)),
        "{:?}",
        r.unanalyzed
    );
    for line in [41, 49, 57, 80, 88, 135, 152] {
        assert!(has(None, line, "for-update"), "line {line}: {:?}", r.sites);
    }
    assert_eq!(r.sites.iter().filter(|s| s.line == 49).count(), 4);
    assert!(has(None, 120, "for-share"), "{:?}", r.sites);
    for line in [9, 17, 25] {
        assert!(has(Some("cross.ts"), line, "for-update"), "{:?}", r.sites);
    }
}

#[test]
fn constant_text_choices_over_bound_names_the_limit() {
    crate::tests::install_for_test();
    let r = report("constant-choices", &["queries.ts"]);
    for line in [115, 158] {
        let over: Vec<_> = r.unanalyzed.iter().filter(|s| s.line == line).collect();
        assert_eq!(over.len(), 1, "line {line}: {:?}", r.unanalyzed);
        assert_eq!(
            over[0].reason,
            "executor SQL alternatives exceed the analysis limit"
        );
    }
    assert!(r
        .sites
        .iter()
        .any(|s| s.line == 162 && s.category == "for-update"));
    assert_eq!(r.unanalyzed.len(), 3, "{:?}", r.unanalyzed);
    let dyn_sites: Vec<_> = r.unanalyzed.iter().filter(|s| s.line == 167).collect();
    assert_eq!(dyn_sites.len(), 1, "{:?}", r.unanalyzed);
    assert_eq!(dyn_sites[0].reason, "executor SQL could not be resolved");
}
