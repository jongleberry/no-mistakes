use super::{
    evaluate_statement_file, evaluate_unanalyzable_calls, verdict_checks, CompiledOptions,
};
use crate::explicit_columns::{compile_options, evaluate_fragments, judge, RuleOptions};
use no_mistakes_postgres_engine::embedded_dml::embedded_call_facts_with_locations;
use no_mistakes_postgres_engine::{
    extract_embedded_sql_from_source, extract_sql_statement_facts, SchemaCatalog, SqlVerdictStatus,
};
use no_mistakes_postgres_sql::statements::{SqlFactPosition, SqlFactSite, SqlVariantLocations};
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

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-explicit-columns/fixture")
        .join(name)
}

fn load_catalog(root: &Path) -> SchemaCatalog {
    let json = std::fs::read_to_string(root.join("schema.json")).unwrap();
    SchemaCatalog::from_json(&json).unwrap()
}

fn compile(yaml: &str) -> CompiledOptions {
    let opts: RuleOptions = serde_yaml::from_str(yaml).unwrap();
    compile_options(&opts).unwrap()
}

fn load_native_facts(root: &Path, rel: &str) -> no_mistakes_postgres_engine::SqlStatementFileFacts {
    let path = root.join(rel);
    let sql = std::fs::read_to_string(&path).unwrap();
    let mut facts = extract_sql_statement_facts(&sql);
    facts.path = path;
    facts
}

#[test]
fn standalone_version_dependent_width_records_advice() {
    let root = fixture("edges");
    let catalog = load_catalog(&root);
    let opts = compile("schemaCatalogPath: schema.json\nmaxColumns: 33\nunanalyzableSql: advise\n");
    let facts = load_native_facts(&root, "sql/builtin-width.sql");
    let evaluation = evaluate_statement_file(&root, &facts, true, &opts, &catalog, &FsSources);
    assert!(evaluation.findings.is_empty(), "{:#?}", evaluation.findings);
    assert!(
        evaluation.advisories.iter().any(|verdict| {
            verdict.subcheck == "select-star"
                && verdict
                    .residual_reasons
                    .iter()
                    .any(|reason| reason.contains("unknown-relation-width"))
        }),
        "{:#?}",
        evaluation.advisories
    );

    let returning = load_native_facts(&root, "sql/builtin-returning-width.sql");
    let returning_eval =
        evaluate_statement_file(&root, &returning, true, &opts, &catalog, &FsSources);
    assert!(returning_eval.findings.is_empty());
    assert!(returning_eval
        .advisories
        .iter()
        .any(|verdict| verdict.subcheck == "returning-star"));
}

#[test]
fn standalone_version_dependent_width_obeys_fail_and_ignore() {
    let root = fixture("edges");
    let catalog = load_catalog(&root);
    let facts = load_native_facts(&root, "sql/builtin-width.sql");
    for (policy, expected) in [("fail", 1), ("ignore", 0)] {
        let opts = compile(&format!(
            "schemaCatalogPath: schema.json\nmaxColumns: 33\nunanalyzableSql: {policy}\n"
        ));
        let evaluation = evaluate_statement_file(&root, &facts, true, &opts, &catalog, &FsSources);
        assert_eq!(evaluation.findings.len(), expected, "{policy}");
        assert!(evaluation.advisories.is_empty(), "{policy}");
    }
}

#[test]
fn standalone_returning_version_dependent_width_obeys_fail_policy() {
    let root = fixture("edges");
    let catalog = load_catalog(&root);
    let opts = compile("schemaCatalogPath: schema.json\nmaxColumns: 33\nunanalyzableSql: fail\n");
    let facts = load_native_facts(&root, "sql/builtin-returning-width.sql");
    let evaluation = evaluate_statement_file(&root, &facts, true, &opts, &catalog, &FsSources);
    assert_eq!(evaluation.findings.len(), 1);
    let finding = &evaluation.findings[0].finding;
    assert_eq!(finding.file, "sql/builtin-returning-width.sql");
    assert_eq!(finding.line, 1);
    assert_eq!(finding.target.as_deref(), Some("unanalyzable"));
    assert!(
        finding
            .message
            .contains("unknown-relation-width: RETURNING *"),
        "{finding:#?}"
    );
}

#[test]
fn recovered_executor_version_dependent_width_obeys_fail_advise_and_ignore() {
    let root = fixture("system-width");
    let catalog = load_catalog(&root);
    let query_path = root.join("queries.mts");
    let source = std::fs::read_to_string(&query_path).unwrap();
    for (policy, expected_findings, expected_advisories) in
        [("fail", 3, 1), ("advise", 0, 2), ("ignore", 0, 2)]
    {
        let opts = compile(&format!(
            "importSpecifier: '@example/db'\nschemaCatalogPath: schema.json\nmaxColumns: 33\nunanalyzableSql: {policy}\n"
        ));
        let embedded =
            extract_embedded_sql_from_source(&query_path, &source, &opts.policy.embedded);
        let mut findings = evaluate_unanalyzable_calls(
            &root,
            &opts,
            &[&embedded],
            "executed SQL is not statically recoverable for explicit columns",
        );
        let mut advisories = Vec::new();
        let statements = embedded_call_facts_with_locations(&embedded, false, false, true);
        for facts in &statements {
            if policy == "advise" {
                let status = judge("select-star", facts, &opts.policy, &catalog).status;
                let has_pg_class = facts
                    .selects
                    .iter()
                    .flat_map(|select| &select.star_projections)
                    .any(|star| star.relation.contains("pg_class"));
                assert_eq!(
                    status,
                    if has_pg_class {
                        SqlVerdictStatus::Abstain
                    } else {
                        SqlVerdictStatus::ProvenClear
                    }
                );
            }
            let eval = evaluate_statement_file(&root, facts, false, &opts, &catalog, &FsSources);
            findings.extend(eval.findings.into_iter().map(|item| item.finding));
            advisories.extend(eval.advisories);
        }
        let frag_eval = evaluate_fragments(
            &embedded,
            "queries.mts",
            Some(&source),
            &opts.policy,
            &catalog,
        );
        findings.extend(frag_eval.findings);
        advisories.extend(frag_eval.advisories);
        assert_eq!(findings.len(), expected_findings, "{policy}: {findings:#?}");
        if policy == "fail" {
            assert!(
                findings.iter().any(|finding| {
                    finding.file == "queries.mts"
                        && finding.target.as_deref() == Some("unanalyzable")
                        && finding.message.contains("unknown-relation-width: SELECT *")
                }),
                "{findings:#?}"
            );
        }
        let width_advisories = advisories
            .iter()
            .filter(|verdict| {
                verdict.advisory
                    && verdict
                        .residual_reasons
                        .iter()
                        .any(|reason| reason.contains("unknown-relation-width"))
            })
            .count();
        assert_eq!(
            width_advisories, expected_advisories,
            "{policy}: {advisories:#?}"
        );
    }
}

#[test]
fn native_parse_failures_verdict_checks_and_foreign_source_are_handled() {
    let root = fixture("edges");
    let catalog = load_catalog(&root);
    let full = compile("schemaCatalogPath: schema.json\n");
    assert_eq!(verdict_checks(&full), vec!["select-star", "returning-star"]);
    let no_returning = compile("schemaCatalogPath: schema.json\ncheckReturning: false\n");
    assert_eq!(verdict_checks(&no_returning), vec!["select-star"]);

    let mut unparseable = extract_sql_statement_facts("SELECT FROM WHERE;");
    unparseable.path = root.join("sql/qualified.sql");
    assert!(unparseable.parse_failed);

    let fail_eval = evaluate_statement_file(&root, &unparseable, true, &full, &catalog, &FsSources);
    assert_eq!(fail_eval.findings.len(), 1);
    assert_eq!(
        fail_eval.findings[0].finding.target.as_deref(),
        Some("unanalyzable")
    );
    assert!(fail_eval.advisories.is_empty());

    let advise = compile("schemaCatalogPath: schema.json\nunanalyzableSql: advise\n");
    let advise_eval =
        evaluate_statement_file(&root, &unparseable, true, &advise, &catalog, &FsSources);
    assert!(advise_eval.findings.is_empty());
    assert_eq!(advise_eval.advisories.len(), 1);
    assert_eq!(advise_eval.advisories[0].subcheck, "native-sql-parse");

    let mut foreign = load_native_facts(&root, "sql/join-wide.sql");
    let origin = root.join("sql/qualified.sql");
    let mut locations = SqlVariantLocations::default();
    locations.positions.insert(
        SqlFactSite::Star(0, 0),
        SqlFactPosition {
            sql_line: 1,
            sql_column: 1,
            source_line: 1,
            source_offset: Some(0),
            source_path: Some(origin),
        },
    );
    foreign.variant_locations = Some(locations);
    let eval = evaluate_statement_file(&root, &foreign, false, &full, &catalog, &FsSources);
    assert!(eval
        .findings
        .iter()
        .any(|item| item.finding.file == "sql/qualified.sql"));

    let mut wrapped =
        extract_sql_statement_facts("SELECT row_to_json(pg_class.*) FROM pg_catalog.pg_class;");
    wrapped.path = root.join("sql/builtin-width.sql");
    let width_opts =
        compile("schemaCatalogPath: schema.json\nmaxColumns: 33\nunanalyzableSql: fail\n");
    assert!(
        evaluate_statement_file(&root, &wrapped, true, &width_opts, &catalog, &FsSources)
            .findings
            .is_empty()
    );

    let mut unresolved = extract_sql_statement_facts("SELECT * FROM missing_relation;");
    unresolved.path = root.join("sql/builtin-width.sql");
    assert!(
        evaluate_statement_file(&root, &unresolved, true, &width_opts, &catalog, &FsSources)
            .findings
            .is_empty()
    );
}
