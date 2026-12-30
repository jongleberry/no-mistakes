use super::fragment_graph_facts::{consumer, exhausted, producer};
use no_mistakes_core::codebase::analysis_session::AnalysisSession;
use no_mistakes_core::codebase::check_facts::{CheckFactMap, CheckFileFacts};
use no_mistakes_core::codebase::rules::run::{
    run_check_with_config_facts_playwright_and_graph, PreparedRulesCheck,
};
use no_mistakes_core::config::v2::schema::{RuleDef, RuleScope};
use no_mistakes_core::config::v2::NoMistakesConfig;
use std::path::PathBuf;
use std::sync::Arc;

#[test]
fn incomplete_value_flow_keeps_fragment_escape_findings() {
    let (findings, session) = run_gap(&fragment_config());
    assert!(
        findings.iter().any(|finding| {
            finding.rule == "postgres-sql-fragment-escape"
                && finding.file == "extend.ts"
                && finding.target.as_deref() == Some("widgetColumns")
        }),
        "{findings:?}"
    );
    let gaps = session.check_failures();
    assert!(
        gaps.iter().any(|gap| {
            gap.consumer == "postgres-sql-fragment-escape"
                && gap.message.contains("wide.ts")
                && gap.message.contains("incomplete (analysis budget)")
        }),
        "{gaps:?}"
    );
}

#[test]
fn incomplete_value_flow_keeps_fragment_escape_when_a_sibling_needs_calls() {
    let mut config = fragment_config();
    config.rules.push(RuleDef {
        rule: "unconstructed-error-class".to_string(),
        scope: Some(RuleScope::Repository),
        ..RuleDef::default()
    });
    let (findings, session) = run_gap(&config);
    assert!(
        findings
            .iter()
            .any(|finding| finding.rule == "postgres-sql-fragment-escape"),
        "{findings:?}"
    );
    assert!(
        findings
            .iter()
            .all(|finding| finding.rule != "unconstructed-error-class"),
        "{findings:?}"
    );
    assert!(!session.check_consumer_ready("unconstructed-error-class"));
}

fn run_gap(
    config: &NoMistakesConfig,
) -> (
    Vec<no_mistakes_core::codebase::rules::RuleFinding>,
    Arc<AnalysisSession>,
) {
    let root = no_mistakes_core::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/postgres-sql-fragment-escape/fixtures/value-flow-gap"),
    );
    let columns = root.join("columns.ts");
    let extend = root.join("extend.ts");
    let wide = root.join("wide.ts");
    let source = std::fs::read_to_string(&extend).expect("saved extend.ts");
    let append = source.find("widgetColumns.append(extra)").expect("append");
    let start = u32::try_from(append).expect("offset");
    let end = start + u32::try_from("widgetColumns.append(extra)".len()).expect("end");
    let mut facts = CheckFactMap::default();
    facts.graph_files_complete = true;
    facts.graph_plan = no_mistakes_core::codebase::ts_source::facts::TsFactPlan {
        imports: true,
        function_calls: true,
        value_flow: true,
        ..Default::default()
    };
    insert(&mut facts, columns, producer());
    let mut extend_facts = consumer(&source, start, end);
    extend_facts.imported_bindings.push(
        no_mistakes_core::codebase::dependencies::extract::ImportedBinding {
            specifier: "./wide".to_owned(),
            local: "widgetNote".to_owned(),
            imported: "widgetNote".to_owned(),
            kind: no_mistakes_core::codebase::dependencies::extract::ImportedBindingKind::Named,
            is_type_only: false,
        },
    );
    insert(&mut facts, extend, extend_facts);
    insert(&mut facts, wide, exhausted());
    let session = AnalysisSession::disabled();
    session.enable_partial_checks();
    let tsconfig = no_mistakes_core::codebase::ts_resolver::TsConfig {
        dir: root.clone(),
        paths_dir: root.clone(),
        ..Default::default()
    };
    let catalog = no_mistakes_core::codebase::ts_resolver::TsConfigCatalog::forced(
        &root,
        tsconfig.clone(),
        None,
    );
    let findings = run_check_with_config_facts_playwright_and_graph(
        PreparedRulesCheck {
            session: Arc::clone(&session),
            root: &root,
            config_path: None,
            tsconfig_path: None,
            shared: &facts,
            prepared_playwright: None,
            config,
            prepared_graph: None,
            prepared_tsconfig: &tsconfig,
            prepared_tsconfig_catalog: &catalog,
            prepared_vitest_projects: None,
            prepared_playwright_projects: None,
            inferred_roots: None,
            sources: None,
        },
        None,
    )
    .expect("fragment escape runs when one file exhausts value flow");
    (findings, session)
}

fn fragment_config() -> NoMistakesConfig {
    let mut config = NoMistakesConfig::default();
    config.rules.push(RuleDef {
        rule: "postgres-sql-fragment-escape".to_string(),
        scope: Some(RuleScope::Repository),
        options: serde_yaml::from_str(
            "trustedSqlTags:\n  - {module: \"@example/sql\", name: default}",
        )
        .expect("options"),
        ..RuleDef::default()
    });
    config
}

fn insert(
    facts: &mut CheckFactMap,
    file: PathBuf,
    ts: no_mistakes_core::codebase::ts_source::facts::TsFileFacts,
) {
    facts.graph_files.push(file.clone());
    let mut entry = CheckFileFacts::default();
    entry.ts = Arc::new(ts);
    facts.ts.insert(file, Arc::new(entry));
}
