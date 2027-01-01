use super::RULES;
use no_mistakes_core::codebase::check_facts::CheckFileFacts;
use no_mistakes_core::codebase::ts_source::facts::{TsFactContext, TsFileFacts};
use std::path::PathBuf;
use std::sync::Arc;

pub(crate) fn ensure_installed() {
    no_mistakes_core::codebase::rules::rule_set::install_graph_policy_for_tests(&RULES);
}

pub(crate) fn file_facts(ts: TsFileFacts) -> Arc<CheckFileFacts> {
    let mut facts = CheckFileFacts::default();
    facts.ts = Arc::new(ts);
    Arc::new(facts)
}

pub(crate) fn fact_context(root: PathBuf) -> TsFactContext {
    let mut context = TsFactContext::default();
    context.root = root;
    context
}

#[test]
fn aggregate_check_propagates_server_route_missing_boundary_facts_error() {
    ensure_installed();
    let root = no_mistakes_core::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/server-route-client-boundary/fixture/fail"),
    );
    let config = root.join("boundary-only.no-mistakes.yml");
    let shared = no_mistakes_core::codebase::check_facts::collect_check_facts(
        &root,
        no_mistakes_core::codebase::ts_source::discover_files(&root, &[]),
        no_mistakes_core::codebase::check_facts::CheckFactPlan::default(),
    );

    let error = no_mistakes_core::codebase::rules::run_check_with_facts(
        &root,
        Some(&config),
        None,
        &shared,
    )
    .unwrap_err();

    assert_eq!(
        error.to_string(),
        format!(
            "server-route-client-boundary requires boundary facts for {}",
            root.join("backend/api/client.ts").display()
        )
    );
}

fn check_boundary_fixture(name: &str) -> Vec<no_mistakes_rule_kernel::finding::RuleFinding> {
    let root = no_mistakes_core::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/server-route-client-boundary")
            .join(name),
    );
    let config =
        no_mistakes_core::config::v2::load_v2_config(&root, Some(&root.join("default.yml")))
            .unwrap();
    crate::server_route_client_boundary::check(&root, &config).unwrap()
}

#[test]
fn common_method_names_need_request_evidence() {
    let findings = check_boundary_fixture("receiver-types");
    for (path, count) in [
        ("Api/Owners.cs", 7),
        ("Api/Chains.cs", 6),
        ("Api/Inline.cs", 3),
        ("Swift/Sources/Api/Chains.swift", 7),
        ("Rust/src/routes.rs", 4),
    ] {
        assert_eq!(
            findings.iter().filter(|f| f.file == path).count(),
            count,
            "{path}"
        );
    }
    assert_eq!(findings.len(), 27, "{findings:?}");
    let findings = check_boundary_fixture("ordinary");
    assert_eq!(findings.len(), 8, "{findings:?}");
    assert!(findings
        .iter()
        .all(|f| f.file.to_lowercase().contains("/client.")));
}

#[test]
fn qualified_owners_and_factory_results() {
    let findings = check_boundary_fixture("factory-owners");
    for (file, count) in [
        ("Api/Factories.cs", 8),
        ("Api/External.cs", 6),
        ("Api/Owners.cs", 6),
        ("Swift/Sources/Api/Owners.swift", 3),
    ] {
        assert_eq!(
            findings.iter().filter(|f| f.file == file).count(),
            count,
            "{file}: {findings:?}"
        );
    }
    assert_eq!(findings.len(), 23, "{findings:?}");
}
