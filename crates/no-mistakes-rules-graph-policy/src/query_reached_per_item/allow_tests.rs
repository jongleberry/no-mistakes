use super::{config::Options, *};
use crate::call_site_allow as allow;
use no_mistakes_core::codebase::check_facts::{
    collect_check_facts_with_graph_files_playwright_and_sources, CheckFactPlan,
};
use no_mistakes_core::codebase::rules::allow_audit::AllowAudit;
use no_mistakes_core::codebase::ts_source::facts::TsFactPlan;

enum Scenario {
    Narrowed,
    NarrowedGraph,
    Failed,
    Missing,
}

fn assert_audit(scenario: Scenario) {
    let failed = matches!(scenario, Scenario::Failed);
    let root =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/check/unused-allow-entries");
    let root = no_mistakes_core::codebase::ts_resolver::normalize_path(&root);
    let config = no_mistakes_core::config::v2::load_v2_config(&root, None).unwrap();
    let application = config.rule_applications(RULE_ID)[0];
    let options: Options = application.try_rule_options().unwrap();
    let files = [
        root.join("src/entry.mts"),
        if failed {
            root.join("../unused-allow-entries-failed/query.mts")
        } else {
            root.join("src/query.mts")
        },
    ];
    let sources =
        no_mistakes_core::codebase::rules::source_access::complete_source_store_for_files(&files);
    let mut facts = collect_check_facts_with_graph_files_playwright_and_sources(
        &root,
        files.to_vec(),
        files.to_vec(),
        CheckFactPlan {
            graph: TsFactPlan::imports(),
            ..Default::default()
        },
        None,
        sources.clone(),
    );
    match scenario {
        Scenario::Narrowed => facts.files = vec![files[1].clone()],
        Scenario::NarrowedGraph => facts.graph_files = vec![files[1].clone()],
        Scenario::Missing => {
            assert!(facts.ts.remove(&files[1]).is_some());
        }
        Scenario::Failed => {}
    }
    let filter = no_mistakes_core::codebase::rules::path_filter::RulePathFilter::new(
        &root,
        &config,
        application,
    )
    .unwrap();
    let audit = AllowAudit::new_files(
        &root,
        &config,
        application,
        Some(&sources),
        "allow",
        options.allow.len(),
    );
    let findings = allow::finish(
        &root,
        &facts,
        Some(&sources),
        &filter,
        &options.allow,
        &audit,
    );
    if matches!(scenario, Scenario::Failed | Scenario::Missing) {
        assert_eq!(findings.len(), 1, "{findings:?}");
        assert_eq!(
            findings[0].target.as_deref(),
            Some("src/missing.mts#retired")
        );
    } else {
        assert!(findings.is_empty(), "{findings:?}");
    }
}

#[test]
fn supporting_graph_files_outside_selected_scope_are_not_audited() {
    crate::tests::ensure_installed();
    assert_audit(Scenario::Narrowed);
}

#[test]
fn failed_facts_only_leave_the_absent_file_proof_eligible() {
    crate::tests::ensure_installed();
    assert_audit(Scenario::Failed);
}

#[test]
fn missing_facts_only_leave_the_absent_file_proof_eligible() {
    crate::tests::ensure_installed();
    assert_audit(Scenario::Missing);
}

#[test]
fn primary_facts_outside_the_query_graph_are_not_audited() {
    crate::tests::ensure_installed();
    assert_audit(Scenario::NarrowedGraph);
}

fn selector_root() -> std::path::PathBuf {
    no_mistakes_core::test_support::rule_fixture_root("query-reached-per-item")
        .with_file_name("allow-function")
}

#[test]
fn function_allowance_leaves_other_callers_visible() {
    crate::tests::ensure_installed();
    let root = selector_root();
    let unallowed =
        no_mistakes_core::codebase::rules::run_check(&root, Some(&root.join("no-allow.yml")), None)
            .unwrap();
    assert_eq!(
        unallowed
            .iter()
            .map(|finding| finding.line)
            .collect::<Vec<_>>(),
        [4, 8]
    );
    let findings = no_mistakes_core::codebase::rules::run_check(&root, None, None).unwrap();
    assert_eq!(findings.len(), 1, "{findings:#?}");
    assert_eq!(findings[0].file, "entry.mts");
    assert_eq!(findings[0].line, 8);
    assert!(findings[0].message.contains("processItems"));
    let file_only = no_mistakes_core::codebase::rules::run_check(
        &root,
        Some(&root.join("file-only.yml")),
        None,
    )
    .unwrap();
    assert!(file_only.is_empty(), "{file_only:#?}");
}

#[test]
fn unused_function_and_legacy_file_allowances_are_reported() {
    crate::tests::ensure_installed();
    let root = selector_root();
    let findings =
        no_mistakes_core::codebase::rules::run_check(&root, Some(&root.join("hygiene.yml")), None)
            .unwrap();
    let unused = findings
        .iter()
        .filter(|finding| finding.rule == "unused-allow-entry")
        .collect::<Vec<_>>();
    assert_eq!(unused.len(), 4, "{findings:#?}");
    for selector in ["removedFunction", "otherQuery", "entry.mts:4", "clean.mts"] {
        assert!(
            unused
                .iter()
                .any(|finding| finding.message.contains(selector)),
            "{unused:#?}"
        );
    }
    assert!(findings
        .iter()
        .any(|finding| finding.rule == RULE_ID && finding.line == 8));
}

#[test]
fn function_selectors_require_a_nonempty_name() {
    crate::tests::ensure_installed();
    let root = selector_root();
    let error = no_mistakes_core::codebase::rules::run_check(
        &root,
        Some(&root.join("empty-function.yml")),
        None,
    )
    .unwrap_err();
    assert!(error.to_string().contains("non-empty function"), "{error}");
}
