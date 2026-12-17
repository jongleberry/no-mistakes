use super::{clauses::clause_target, CompiledOptions};
use no_mistakes_postgres_engine::{SqlBranchJudgment, SqlStatementFileFacts};

pub fn checks(opts: &CompiledOptions) -> Vec<String> {
    let mut checks = opts
        .banned
        .iter()
        .map(|kind| format!("statement:{kind}"))
        .chain(opts.settings.iter().map(|name| format!("setting:{name}")))
        .chain(opts.clauses.iter().map(|clause| clause_target(*clause)))
        .collect::<Vec<_>>();
    if opts
        .plan_evidence
        .as_ref()
        .is_some_and(|o| o.has_scenarios() || o.has_manifests())
    {
        checks.push("plan-evidence".into());
    }
    checks.sort();
    checks
}

pub fn judge(
    check: &str,
    statement: &SqlStatementFileFacts,
    plan_finding: impl Fn(
        &no_mistakes_postgres_sql::statement_facts::SqlPlanQuery,
    ) -> Option<no_mistakes_rule_kernel::finding::RuleFinding>,
) -> SqlBranchJudgment {
    let violates = match check.split_once(':') {
        Some(("statement", kind)) => statement
            .statement_kinds
            .iter()
            .any(|item| item.kind == kind),
        Some(("setting", name)) => statement
            .setting_uses
            .iter()
            .any(|setting| setting.name == name),
        Some(("clause", name)) => statement
            .clause_uses
            .iter()
            .any(|used| used.clause.name() == name),
        None if check == "plan-evidence" => {
            return plan_evidence_judgment(statement, plan_finding);
        }
        _ => false,
    };
    if violates {
        SqlBranchJudgment::violation(true)
    } else {
        SqlBranchJudgment::clear()
    }
}

fn plan_evidence_judgment(
    statement: &SqlStatementFileFacts,
    plan_finding: impl Fn(
        &no_mistakes_postgres_sql::statement_facts::SqlPlanQuery,
    ) -> Option<no_mistakes_rule_kernel::finding::RuleFinding>,
) -> SqlBranchJudgment {
    let mut unproven = false;
    for query in &statement.plan_queries {
        if query.marker_unproven {
            unproven = true;
            continue;
        }
        if plan_finding(query).is_some() {
            return SqlBranchJudgment::violation(true);
        }
    }
    if unproven {
        SqlBranchJudgment::abstain("unproven-plan-scenario")
    } else {
        SqlBranchJudgment::clear()
    }
}
