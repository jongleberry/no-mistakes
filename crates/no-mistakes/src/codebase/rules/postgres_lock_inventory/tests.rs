use super::*;
use crate::codebase::analysis_session::AnalysisSession;
use crate::config::v2::schema::RuleScope;

fn fixture(scenario: &str) -> PathBuf {
    crate::test_support::fixture_root("postgres-lock-inventory-core").join(scenario)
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
        options: crate::codebase::postgres::tests::fixture_rule_options(
            "importSpecifier: '@example/db'\nhelpers: [reserveJob]",
        ),
        ..Default::default()
    });
    let sources = super::super::source_store_for_files(&files);
    let facts = super::super::prepare_sql_rule_facts(&root, &config, &files, &sources, RULE_ID)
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
    use crate::codebase::postgres::statements::SqlFactSite;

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
    let root = fixture("scoped");
    let standalone = crate::postgres_lock_inventory::run(
        &crate::postgres_lock_inventory::PostgresLockInventoryOptions {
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
        crate::codebase::postgres::helper_call_site_files(&root, &config, &files).unwrap(),
        vec![root.join("app.ts")]
    );
    let sources = super::super::source_store_for_files(&files);
    let facts =
        super::super::prepare_sql_rule_facts(&root, &config, &files, &sources, RULE_ID).unwrap();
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
    let saved = crate::test_support::materialize_saved_fixture(&fixture("invalid-baselines"));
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
    assert_eq!(stale_findings[0].target.as_deref(), Some("stale-baseline"));
    assert!(stale_findings[0].message.contains("2 fewer unanalyzed"));
}

#[test]
fn invalid_baseline_rejects_zero_source_lines() {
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
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-lock-inventory/fixture/routine-reasons");
    let session = AnalysisSession::new(None);
    let config = session
        .config(&root, Some(Path::new(".no-mistakes.yml")))
        .unwrap();
    let files = [root.join("locks.sql")];
    let sources = super::super::source_store_for_files(&files);
    let facts =
        super::super::prepare_sql_rule_facts(&root, &config, &files, &sources, RULE_ID).unwrap();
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

// Regression coverage for #8945: SQL picking between constant texts through
// helper calls resolves into one form per combination, a lock present in only
// one form is still found, and a statement whose forms exceed the analysis
// bound stays unresolved with a gap reason naming the limit.
#[test]
fn constant_text_choices_resolve_through_helper_calls() {
    let report = report("constant-choices", &["queries.ts", "cross.ts", "filters.ts"]);
    assert!(
        report
            .unanalyzed
            .iter()
            .all(|site| site.line != 41 && site.line != 49 && site.line != 57),
        "the issue's literal-option shapes resolve: {:?}",
        report.unanalyzed
    );
    for line in [41, 49, 57, 80, 88, 135, 152] {
        assert!(
            report
                .sites
                .iter()
                .any(|site| site.line == line && site.category == "for-update"),
            "for-update site at line {line}: {:?}",
            report.sites
        );
    }
    // The literal option at the call site picks one arm: fewer forms than the
    // opaque parameter, which keeps every combination.
    let opaque = report
        .sites
        .iter()
        .filter(|site| site.line == 49)
        .count();
    assert_eq!(opaque, 4, "four forms of the undecidable option");
    // `FOR SHARE` exists in only one arm of the conditional tail; the lock
    // must be found even though the other arm has none.
    assert!(
        report
            .sites
            .iter()
            .any(|site| site.line == 120 && site.category == "for-share"),
        "lock in only one form: {:?}",
        report.sites
    );
    // The same shapes resolve when the helpers live in another module; the
    // lock position is the line of the `FOR UPDATE` text in the template.
    for line in [9, 17, 25] {
        assert!(
            report.sites.iter().any(|site| site.file == "cross.ts"
                && site.line == line
                && site.category == "for-update"),
            "cross-module for-update at line {line}: {:?}",
            report.sites
        );
    }
}

#[test]
fn constant_text_choices_over_bound_names_the_limit() {
    let report = report("constant-choices", &["queries.ts"]);
    // Five independent boolean-ish options multiply into 32 forms, over the
    // bound; four options stay at the bound and still resolve (line 152).
    // Line 115 multiplies inline at the call; line 158 composes the same 32
    // forms in a variable first — the limit must be named for both, because
    // the variable's declaration remembers the hit.
    for line in [115, 158] {
        let over: Vec<_> = report
            .unanalyzed
            .iter()
            .filter(|site| site.line == line)
            .collect();
        assert_eq!(
            over.len(),
            1,
            "the over-bound statement at line {line} stays unresolved: {:?}",
            report.unanalyzed
        );
        assert_eq!(
            over[0].reason, "executor SQL alternatives exceed the analysis limit",
            "the gap at line {line} names the limit so it can be told apart from dynamic SQL"
        );
    }
    // Four options in a variable stay at the bound and resolve; the lock
    // position is the line of the `FOR UPDATE` text inside the template.
    assert!(
        report
            .sites
            .iter()
            .any(|site| site.line == 162 && site.category == "for-update"),
        "the at-bound variable form resolves: {:?}",
        report.unanalyzed
    );
    // The over-bound lines and the genuinely dynamic call are the only
    // unresolved executor calls in the file.
    assert_eq!(
        report.unanalyzed.len(),
        3,
        "every other shape resolves: {:?}",
        report.unanalyzed
    );
    // One over-limit statement must not lend its reason to an unrelated
    // dynamic call in the same file: `runAnything` composes no alternatives,
    // so its gap stays the generic one.
    let dynamic: Vec<_> = report
        .unanalyzed
        .iter()
        .filter(|site| site.line == 167)
        .collect();
    assert_eq!(
        dynamic.len(),
        1,
        "the dynamic call beside the over-limit statement is reported: {:?}",
        report.unanalyzed
    );
    assert_eq!(
        dynamic[0].reason, "executor SQL could not be resolved",
        "unrelated dynamic SQL keeps the generic reason"
    );
}
