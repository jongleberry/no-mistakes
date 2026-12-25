use super::{clauses::clause_target, CompiledOptions};
use no_mistakes_postgres_engine::{SqlBranchJudgment, SqlResidualReason, SqlStatementFileFacts};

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

/// Saved-plan and manifest results for one plan query, already separated.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PlanEvidenceCheck {
    Satisfied,
    Violation,
    Unproven,
}

/// A saved-plan miss is definite. Marker uncertainty abstains only when the
/// manifest applies to this shape and no saved-plan violation takes precedence.
pub fn classify_plan_evidence(
    scenario_violation: bool,
    manifest_finding: bool,
    marker_unproven: bool,
) -> PlanEvidenceCheck {
    if scenario_violation || (manifest_finding && !marker_unproven) {
        PlanEvidenceCheck::Violation
    } else if manifest_finding && marker_unproven {
        PlanEvidenceCheck::Unproven
    } else {
        PlanEvidenceCheck::Satisfied
    }
}

pub fn judge(
    check: &str,
    statement: &SqlStatementFileFacts,
    plan_check: impl Fn(&no_mistakes_postgres_sql::statement_facts::SqlPlanQuery) -> PlanEvidenceCheck,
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
            return plan_evidence_judgment(statement, plan_check);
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
    plan_check: impl Fn(&no_mistakes_postgres_sql::statement_facts::SqlPlanQuery) -> PlanEvidenceCheck,
) -> SqlBranchJudgment {
    let mut unproven = false;
    for query in &statement.plan_queries {
        match plan_check(query) {
            PlanEvidenceCheck::Violation => return SqlBranchJudgment::violation(true),
            PlanEvidenceCheck::Unproven => unproven = true,
            PlanEvidenceCheck::Satisfied => {}
        }
    }
    if unproven {
        SqlBranchJudgment::abstain(SqlResidualReason::UnprovenPlanScenario)
    } else {
        SqlBranchJudgment::clear()
    }
}
