use super::{sql_rel, CompiledOptions, RULE_ID};
use crate::codebase::check_facts::SqlFactContext;
use crate::codebase::postgres::collect_prepared_schema_facts;
use crate::codebase::ts_source::SourceStore;
use anyhow::Context;
use no_mistakes_postgres_rules::sql_statement_policy as evaluator;
use std::path::{Path, PathBuf};

pub(super) fn scan(
    root: &Path,
    opts: &CompiledOptions,
    files: &[PathBuf],
    sources: &SourceStore,
    facts: &dyn SqlFactContext,
) -> anyhow::Result<crate::codebase::rules::PostgresFindings> {
    let policy = &opts.policy;
    let prepared = facts.prepared();
    let schema_facts = collect_prepared_schema_facts(root, files, &policy.schema, prepared)
        .context(format!("{RULE_ID} failed to collect PostgreSQL facts"))?;
    let mut findings = crate::codebase::rules::PostgresFindings::default();
    let directory = if let Some(options) = &policy.plan_evidence {
        let (evidence, directory) =
            evaluator::plan_evidence::collect(root, &schema_facts, options, |path| {
                sources.parse_json_path(path).is_ok()
            })?;
        findings.extend(evidence);
        directory
    } else {
        None
    };
    let mut plan_sites = std::collections::HashMap::new();
    let mut dedup = crate::codebase::rules::VariantFindingDedup::for_root(root, sources);
    for file in &schema_facts {
        let rel = sql_rel(root, &file.path);
        findings.extend(evaluator::schema_findings(&rel, file, policy));
    }
    if !policy.embedded.selects_executors() {
        return Ok(findings);
    }
    let checks = if facts.wants_sql_verdicts() {
        evaluator::checks(policy)
    } else {
        Vec::new()
    };
    for path in files
        .iter()
        .filter(|path| crate::codebase::dependencies::extract::is_indexable(path))
    {
        let embedded = prepared.embedded_sql(path, &policy.embedded)?;
        let rel = sql_rel(root, path);
        let statements = prepared.postgres_statements(path, Some(&policy.embedded))?;
        let plan_finding = |plan: &no_mistakes_postgres_sql::statement_facts::SqlPlanQuery| {
            policy
                .plan_evidence
                .as_ref()
                .filter(|o| o.has_scenarios())?
                .finding(
                    directory.as_deref(),
                    |path, sql| {
                        let value = sources.parse_json_path(path).ok()?;
                        Some(value["sql"].as_str() == Some(sql) && !value["plan"].is_null())
                    },
                    &rel,
                    &plan.query,
                    &plan.key,
                )
        };
        crate::codebase::postgres::record_sql_policy_verdicts(
            crate::codebase::postgres::SqlPolicyVerdictContext {
                facts,
                embedded,
                statements,
            },
            RULE_ID,
            &rel,
            &policy.embedded,
            &checks,
            policy.advise_unanalyzable,
            |check, _, statement| evaluator::judge(check, statement, plan_finding),
        );
        if policy.fail_unanalyzable {
            for call in &embedded.calls {
                if call.is_unanalyzable() {
                    findings.push(evaluator::unanalyzable(&rel, call.line.max(1) as usize));
                }
            }
        }
        let source = no_mistakes_rule_kernel::source_access::read_language_source(sources, path);
        for file in statements {
            for (i, query) in file.plan_queries.iter().enumerate() {
                if let Some(finding) = plan_finding(query) {
                    plan_sites
                        .entry(query.key.clone())
                        .or_insert_with(|| {
                            crate::codebase::rules::VariantFindingDedup::for_root(root, sources)
                        })
                        .push(
                            &mut findings,
                            file,
                            crate::codebase::postgres::statements::SqlFactSite::PlanQuery(i),
                            source.as_deref(),
                            finding,
                        );
                }
            }
            for (site, finding) in evaluator::statement_findings(&rel, file, policy) {
                dedup.push(&mut findings, file, site, source.as_deref(), finding);
            }
        }
    }
    findings.sort();
    Ok(findings)
}
