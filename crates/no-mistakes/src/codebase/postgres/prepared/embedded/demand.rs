use crate::codebase::check_facts::CheckFactPlan;
use crate::codebase::postgres_analysis::scans::EmbeddedSqlRuleScan;

pub(super) struct ProfileDemand {
    pub(super) statements_requested: bool,
    pub(super) variants_only: bool,
    pub(super) catalog_counts_complexity: bool,
    pub(super) collect_plan_queries: bool,
}

pub(super) fn for_profile(plan: &CheckFactPlan, scans: &[EmbeddedSqlRuleScan]) -> ProfileDemand {
    let direct_or_catalog_counts = scans.is_empty()
        || scans
            .iter()
            .any(|scan| scan.rule_id == "postgres-catalog-counts");
    let catalog_counts_complexity =
        plan.postgres_embedded_query_complexity && direct_or_catalog_counts;
    let direct_or_statement_policy = scans.is_empty()
        || scans
            .iter()
            .any(|scan| scan.rule_id == "postgres-sql-statement-policy");
    let statements_requested = plan.postgres_dml
        || plan.postgres_variants
        || plan.baseline_ratchet
        || catalog_counts_complexity;
    ProfileDemand {
        statements_requested,
        catalog_counts_complexity,
        variants_only: !plan.postgres_dml && !plan.baseline_ratchet && !catalog_counts_complexity,
        collect_plan_queries: catalog_counts_complexity
            || (plan.postgres_query_complexity && direct_or_statement_policy),
    }
}
