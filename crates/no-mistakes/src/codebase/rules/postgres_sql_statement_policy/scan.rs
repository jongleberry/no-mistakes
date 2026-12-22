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
    scope: super::manifest::Scope<'_>,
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
    let mut covered_executor_sites = super::raw_sql::CoveredExecutorSites::default();
    let mut dedup = crate::codebase::rules::VariantFindingDedup::for_root(root, sources);
    for file in &schema_facts {
        let rel = sql_rel(root, &file.path);
        findings.extend(evaluator::schema_findings(&rel, file, policy));
    }
    if !policy.embedded.selects_executors() {
        super::raw_sql::append_findings(root, files, prepared, policy, &covered_executor_sites, &mut findings);
        findings.sort();
        return Ok(findings);
    }
    let allowed = match &policy.plan_evidence {
        Some(options) if options.has_manifests() => Some(super::manifest::allowed_ids(
            root,
            sources,
            scope,
            options.manifests(),
        )?),
        _ => None,
    };
    let checks = if facts.wants_sql_verdicts() {
        evaluator::checks(policy)
    } else {
        Vec::new()
    };
    for path in files.iter().filter(|path| {
        crate::codebase::dependencies::extract::is_indexable(path)
            || (!facts.is_low_sql()
                && crate::codebase::postgres::prepared::rust_sql::supports(path, &policy.embedded))
    }) {
        let embedded = prepared.embedded_sql(path, &policy.embedded)?;
        let rel = sql_rel(root, path);
        let statements = prepared.postgres_statements(path, Some(&policy.embedded))?;
        let plan_finding = |plan: &no_mistakes_postgres_sql::statement_facts::SqlPlanQuery| {
            plan_evidence_findings(
                policy,
                directory.as_deref(),
                allowed.as_ref(),
                sources,
                &rel,
                plan,
            )
            .check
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
                for (slot, finding) in plan_evidence_findings(
                    policy,
                    directory.as_deref(),
                    allowed.as_ref(),
                    sources,
                    &rel,
                    query,
                )
                .findings
                .into_iter()
                .enumerate()
                {
                    let site = crate::codebase::postgres::statements::SqlFactSite::PlanQuery(i);
                    if policy.report_raw_sql_literals {
                        covered_executor_sites.record(root, &rel, embedded, file, site.clone());
                    }
                    let marker = query.query.plan_scenario.clone().unwrap_or_default();
                    plan_sites
                        .entry((query.key.clone(), slot, marker))
                        .or_insert_with(|| {
                            crate::codebase::rules::VariantFindingDedup::for_root(root, sources)
                        })
                        .push(&mut findings, file, site, source.as_deref(), finding);
                }
            }
            for (site, finding) in evaluator::statement_findings(&rel, file, policy) {
                if policy.report_raw_sql_literals {
                    covered_executor_sites.record(root, &rel, embedded, file, site.clone());
                }
                dedup.push(&mut findings, file, site, source.as_deref(), finding);
            }
        }
    }
    super::raw_sql::append_findings(root, files, prepared, policy, &covered_executor_sites, &mut findings);
    findings.sort();
    Ok(findings)
}

struct PlanEvidenceReport {
    findings: Vec<no_mistakes_rule_kernel::finding::RuleFinding>,
    check: evaluator::PlanEvidenceCheck,
}

fn plan_evidence_findings(
    policy: &evaluator::CompiledOptions,
    directory: Option<&std::path::Path>,
    allowed: Option<&std::collections::BTreeSet<String>>,
    sources: &SourceStore,
    file: &str,
    plan: &no_mistakes_postgres_sql::statement_facts::SqlPlanQuery,
) -> PlanEvidenceReport {
    let mut findings = Vec::new();
    let mut scenario_violation = false;
    if let Some(options) = policy.plan_evidence.as_ref().filter(|o| o.has_scenarios()) {
        if let Some(finding) = options.finding(
            directory,
            |path, sql| {
                let value = sources.parse_json_path(path).ok()?;
                Some(value["sql"].as_str() == Some(sql) && !value["plan"].is_null())
            },
            file,
            &plan.query,
            &plan.key,
        ) {
            findings.push(finding);
            scenario_violation = true;
        }
    }
    let mut manifest_finding = false;
    if let Some(finding) = policy
        .plan_evidence
        .as_ref()
        .filter(|options| options.has_manifests())
        .zip(allowed)
        .and_then(|(options, allowed)| options.manifest_finding(allowed, file, plan))
    {
        findings.push(finding);
        manifest_finding = true;
    }
    PlanEvidenceReport {
        findings,
        check: evaluator::classify_plan_evidence(
            scenario_violation,
            manifest_finding,
            plan.marker_unproven,
        ),
    }
}
