use no_mistakes_core::codebase::ts_source::SourceStore;
use no_mistakes_postgres_rules::sql_statement_policy as evaluator;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::collections::BTreeSet;
use std::path::Path;

pub(super) struct PlanEvidenceReport {
    pub(super) findings: Vec<RuleFinding>,
    pub(super) check: evaluator::PlanEvidenceCheck,
}

pub(super) fn plan_evidence_findings(
    policy: &evaluator::CompiledOptions,
    directory: Option<&Path>,
    allowed: Option<&BTreeSet<String>>,
    sources: &SourceStore,
    file: &str,
    plan: &no_mistakes_postgres_sql::statement_facts::SqlPlanQuery,
) -> PlanEvidenceReport {
    let mut findings = Vec::new();
    let mut scenario_violation = false;
    if let Some(options) = policy.plan_evidence.as_ref().filter(|o| o.has_scenarios()) {
        let matcher = |path: &Path, sql: &str| {
            let value = sources.parse_json_path(path).ok()?;
            Some(value["sql"].as_str() == Some(sql) && !value["plan"].is_null())
        };
        if let Some(finding) = options.finding(directory, matcher, file, &plan.query, &plan.key) {
            findings.push(finding);
            scenario_violation = true;
        }
    }
    let mut manifest_finding = false;
    if let Some(finding) = policy
        .plan_evidence
        .as_ref()
        .filter(|o| o.has_manifests())
        .zip(allowed)
        .and_then(|(o, allowed)| o.manifest_finding(allowed, file, plan))
    {
        findings.push(finding);
        manifest_finding = true;
    }
    let check = evaluator::classify_plan_evidence(
        scenario_violation,
        manifest_finding,
        plan.marker_unproven,
    );
    PlanEvidenceReport { findings, check }
}
