use no_mistakes_core::codebase::check_facts::CheckFactPlan;
use no_mistakes_core::codebase::postgres_analysis::scans::EmbeddedSqlRuleScan;

pub(super) struct ProfileDemand {
    pub(super) statements_requested: bool,
    pub(super) variants_only: bool,
    pub(super) catalog_counts_complexity: bool,
    pub(super) collect_plan_queries: bool,
    pub(super) bounds: bool,
    pub(super) grouping: bool,
    pub(super) fragments: bool,
}

pub(super) fn for_profile(plan: &CheckFactPlan, scans: &[EmbeddedSqlRuleScan]) -> ProfileDemand {
    // The plan unions every rule's demand, but only these rules read these facts.
    // A profile without scans is a direct request and keeps the whole plan.
    let read_by = |rules: &[&str]| {
        scans.is_empty() || scans.iter().any(|scan| rules.contains(&&*scan.rule_id))
    };
    let direct_or_catalog_counts = read_by(&["postgres-catalog-counts"]);
    let catalog_counts_complexity =
        plan.postgres_embedded_query_complexity && direct_or_catalog_counts;
    let direct_or_statement_policy = read_by(&["postgres-sql-statement-policy"]);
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
        bounds: plan.postgres_bounds && read_by(&["postgres-bounded-statements"]),
        grouping: plan.postgres_grouping && read_by(&["postgres-grouping-not-aggregation"]),
        fragments: plan.postgres_fragments
            && read_by(&["postgres-sql-shape-policy", "postgres-no-offset"]),
    }
}
